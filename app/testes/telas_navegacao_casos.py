#!/usr/bin/env python3
"""Navegação contextual (C8), casos 4 a 10 da matriz (0.9.18), pela tela.

Cada caso confere, com o Rustinho de verdade numa tela virtual (Xvfb):
o disparo (o evento certo leva ao lugar certo), a conclusão, a desistência
sem perder o que já estava feito, que não há ciclo (nenhuma tela empilhada a
mais) e, quando há dinheiro ou dados, que nada é gravado sem um clique.

  8. modo seguro: o aviso leva a Configurações › Backup (restaurar). Pede a
     senha do gerente ao caixa; desistir volta; restaurar continua pedindo a
     confirmação e a senha; nenhum backup é apagado; depois de restaurar, vai
     para a entrada (não retoma a operação de antes).
  5. transferência sem conta de destino: "Cadastrar conta" abre o cadastro
     por cima da transferência; desistir volta a ela com o que foi digitado;
     salvar volta com a conta nova escolhida, sem transferir; só o clique em
     Transferir transfere.
  4. etiquetas com código ambíguo: a peça bloqueada fica à parte ("Não saem
     agora"), com a causa e as opções "Ver duplicatas" e "Abrir a peça"; ir e
     voltar sem resolver não libera nada; resolvida em Duplicatas, volta para
     a lista com a quantidade pedida; nada é impresso sem clique.
  6. rascunho de OS bloqueado por um caixa desatualizado: a saída da OS
     mostra o motivo e as opções (Ver caixas / a seta, que continua sem
     rascunho, como o Esc — 0.9.18, V-4 / Sair
     sem salvar); "Ver caixas" leva a Simultaneidade › Caixas com a guia e o
     caixa destacado; desistir (Esc, ou a senha do gerente) volta à OS com
     tudo; retirar o caixa (decisão do gerente, com motivo) volta à OS só
     quando o núcleo confirma, e o rascunho só é salvo com o clique.
  7. recebimento de um registro inconsistente (dev3.3): a recusa mostra o
     motivo e "Ver o registro" (nada muda de tela sozinho); "Ver o registro"
     leva a Simultaneidade › Caixas com a guia e o registro em primeiro;
     desistir (Esc) volta ao Receber com a janelinha reaberta e o valor de
     antes; aceitar como está (decisão do gerente, com motivo) volta só quando
     o núcleo confirma, e o recebimento só acontece com o clique.
  9b. Duplicatas → "Ver no histórico" filtra pelo registro do conflito; o Esc volta.
  9e. Início → a notificação Fiscal leva à Loja pela guia; desistir volta.
  10b. Comissões: o fechamento pago → "Ver no A pagar" → volta; nada muda.
  9. conferência (9a, 9c, 9d, já feitos na 0.9.17): do Início, o "Ver" das
     pílulas da diferença entre caixas, do caixa de outra loja e da cópia
     que falta leva à parte certa, e o Esc devolve ao Início; o caixa que
     desiste da senha volta ao Início, sem o recado espúrio do
     Backup por trás do pedido da senha.

Abre o Rustinho com o ambiente neutro de telas_d09.py (só X11, sem Wayland,
sem o tema do desktop) e confere, em /proc, que ele está na tela virtual e
sem Wayland antes de qualquer clique. Nada abre na área de trabalho.

    RUSTINHO_TELA=:88 python3 app/testes/telas_navegacao_casos.py [pasta das fotos] [--casos 8,5]
"""

import hashlib
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _aux_nucleo  # noqa: E402
import telas_d09 as base  # noqa: E402
import telas_modo_seguro as seguro  # noqa: E402
from telas_d09 import (PROGRAMA, RAIZ, dentro_do_vao, janelinha_no_vao, pilula_com, pilulas_do_vao,  # noqa: E402
                       setas_da_tela, simples, vao_da_tela)
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":88")
TELA = base.TELA
SENHA = base.SENHA
# O pedido da senha do gerente para consultar (PedirGerente).
PEDIDO = "autorize a consulta"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def tecla_voltar_android():
    """O "voltar" do Android (botão e gesto chegam ao Qt como a tecla Voltar, Qt.Key_Back). Na tela virtual, a tecla
    XF86Back, que o Qt traduz para Qt.Key_Back (Main.qml, Keys.onBackPressed)."""
    xdo("key", "XF86Back")


def cargo_teste(env_extra, *filtro):
    _aux_nucleo.executar("estavel", list(filtro), env_extra, raiz=RAIZ, offline=True)


def montar_loja(pasta, avisos=False):
    extra = {"RUSTINHO_LOJA_TESTE": pasta}
    if avisos:
        extra["RUSTINHO_LOJA_AVISOS"] = "1"
    cargo_teste(extra, "montar_loja_de_teste")


def por_fora(pasta, sql):
    """Muda a loja de teste pelo núcleo (com os gatilhos). Em geral com o Rustinho fechado; com ele aberto vale
    para simular outro computador mudando a loja (o caixa fechado no telas_receber_altura)."""
    cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, "executar_por_fora")


def ler(pasta, sql, *p):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(sql, p).fetchall()
    finally:
        c.close()


def sha(caminho):
    return hashlib.sha256(open(caminho, "rb").read()).hexdigest()


def conferir_ambiente(pid, programa=None):
    """O Rustinho do teste tem de estar na tela virtual, sem Wayland. O ambiente é
    lido só depois de o processo já ser o programa (base.ambiente_do_programa:
    antes do `exec`, o /proc mostra o ambiente de quem o criou; BUG JNAP)."""
    amb = base.ambiente_do_programa(pid, programa)
    if amb is None:
        return False
    return amb.get(b"DISPLAY") == TELA.encode() and b"WAYLAND_DISPLAY" not in amb


# Lacuna 14 da C8 (dev3.3): os mesmos casos no desenho do celular (janela estreita), com
# RUSTINHO_CASOS_CELULAR=1. A janela fica com RUSTINHO_CASOS_CELULAR_DP (padrão 360x780), densidade 1 (os pontos
# dos textos e os cliques valem o mesmo).
CELULAR = os.environ.get("RUSTINHO_CASOS_CELULAR") == "1"
CELULAR_DP = tuple(int(v) for v in os.environ.get("RUSTINHO_CASOS_CELULAR_DP", "360x780").split("x"))


class Rustinho(base.Rustinho):
    def __init__(self, pasta, tela, props, fotos, nome):
        if CELULAR:
            self._abrir_celular(pasta, tela, props, fotos, nome)
        else:
            super().__init__(pasta, tela, props, fotos, nome)
        if CELULAR and conferir_ambiente(self.p.pid):
            self._preparar_janela_celular(*CELULAR_DP)
        if not conferir_ambiente(self.p.pid):
            self.fechar()
            raise RuntimeError("o Rustinho do teste não está na tela virtual (ou tem Wayland): parei antes de clicar")
        self.ambiente_ok = True

    def _abrir_celular(self, pasta, tela, props, fotos, nome):
        """Como base.Rustinho, com o desenho do celular (--celular)."""
        import json
        self.fotos, self.nome = fotos, nome
        self.saida = os.path.join(fotos, nome + ".log")
        env = dict(os.environ, DISPLAY=TELA, QT_QUICK_BACKEND="software", RUSTINHO_DADOS=pasta,
                   QT_LOGGING_RULES="qml.info=true;js.info=true;default.info=true", QT_SCALE_FACTOR="1")
        env.pop("WAYLAND_DISPLAY", None)
        self.log = open(self.saida, "w")
        self.p = subprocess.Popen(
            # --medir-toque: as linhas TOQUE dizem onde está cada campo (para tocar nele antes de digitar).
            # RUSTINHO_ARGS_TESTE: opções a mais, só de teste (como em telas_d09.Rustinho).
            [PROGRAMA, "--textos-da-tela", "--celular", "--medir-toque", *os.environ.get("RUSTINHO_ARGS_TESTE", "").split(),
             "--abrir", tela, "--props", json.dumps(props)],
            env=env, stdout=self.log, stderr=self.log,
        )

    # Instrumentação do modo celular (lacuna 14). Na tela virtual não há gerenciador de janelas: o teclado vai para a
    # janela que tem o foco (ou, sem foco definido, para a que está embaixo do ponteiro), e o Xvfb começa com o
    # ponteiro no meio da tela (x = 720), fora da janela estreita. Sem isto, o Ctrl+Shift+F12 dos textos da tela se
    # perdia e o roteiro nunca lia a tela (1ª rodada, c8_casos_celular_v1: "a tela de entrada não apareceu").
    def _geometria(self, janela):
        g = subprocess.run(["xdotool", "getwindowgeometry", "--shell", janela],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        d = dict(x.split("=", 1) for x in g.stdout.split() if "=" in x)
        return int(d.get("X", -1)), int(d.get("Y", -1)), int(d.get("WIDTH", 0)), int(d.get("HEIGHT", 0))

    def _esperar_janela(self):
        """A janela de verdade deste Rustinho (visível, de mais de 200 px), em até 30 s."""
        for _ in range(150):
            # T034 da 005 (CI 45881659968): se o programa já saiu, não há janela a esperar; o erro diz o porquê (lá, o
            # registro dizia "could not connect to display", e o roteiro esperava 30 s e dizia "não apareceu").
            if self.p.poll() is not None:
                with open(self.saida, errors="replace") as fh:
                    motivo = " | ".join(ln.strip() for ln in fh.readlines()[:3])
                try:
                    vivo = subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True, timeout=10).returncode == 0
                except (OSError, subprocess.TimeoutExpired):
                    vivo = None
                soquete = os.path.exists(f"/tmp/.X11-unix/X{TELA.lstrip(':')}")
                estado = {True: "responde", False: "NÃO responde", None: "sem resposta do xdpyinfo"}[vivo]
                raise RuntimeError(f"INSTRUMENTAÇÃO: o Rustinho saiu antes de abrir a janela (código {self.p.returncode}: "
                                   f"{motivo}; a tela virtual {TELA} {estado} agora; soquete do X "
                                   f"{'existe' if soquete else 'NÃO existe'}) (veja {self.saida})")
            s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.p.pid)],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            for j in s.stdout.split():
                if self._geometria(j)[2] > 200:
                    return j
            time.sleep(0.2)
        raise RuntimeError(f"INSTRUMENTAÇÃO: a janela do Rustinho não apareceu em 30 s (veja {self.saida})")

    def _preparar_janela_celular(self, largura, altura):
        """Espera a janela, põe no canto (os pontos dos textos valem como pontos da tela), dá o tamanho do
        celular e o foco do teclado, e confere lendo a geometria de volta."""
        janela = self._esperar_janela()
        for _ in range(20):
            xdo("windowmove", janela, "0", "0")
            xdo("windowsize", janela, str(largura), str(altura))
            time.sleep(0.5)
            x, y, w, h = self._geometria(janela)
            if (x, y, w, h) == (0, 0, largura, altura):
                break
        else:
            raise RuntimeError(f"INSTRUMENTAÇÃO: a janela ficou em {x},{y} {w}×{h}, e não em 0,0 {largura}×{altura}")
        self._janela = janela
        self._altura = altura
        xdo("windowfocus", "--sync", janela)
        self._ponteiro_dentro()
        time.sleep(1.5)  # o desenho assenta no tamanho novo
        print(f"INSTRUMENTAÇÃO {self.nome}: janela {janela} em 0,0 com {largura}×{altura}, foco e ponteiro nela",
              flush=True)

    def _ponteiro_dentro(self):
        """O ponteiro no canto de baixo, à direita, da janela (como no roteiro de toque), e o foco de volta nela:
        as teclas vão para o Rustinho mesmo depois de uma foto ou de um clique fora."""
        largura, altura = CELULAR_DP
        xdo("mousemove", str(largura - 4), str(altura - 4))
        if getattr(self, "_janela", None):
            xdo("windowfocus", "--sync", self._janela)
        time.sleep(0.15)

    def textos(self):
        """Os textos da tela. No celular, as linhas da medição de toque (TOQUE:, RET:) ficam à parte, em
        self._medidas: elas trazem nomes de botões e não podem contar como texto escrito na tela."""
        if not CELULAR:
            return super().textos()
        self._ponteiro_dentro()
        tudo = super().textos()
        self._medidas = [l for l in tudo if l[2].startswith(("TOQUE:", "RET:"))]
        return [l for l in tudo if not l[2].startswith(("TOQUE:", "RET:"))]

    def pilha(self):
        for _, _, t in self.textos():
            if t.startswith("TESTE_PILHA:"):
                return int(t.split(":")[1])
        return None

    def tem(self, pedaco):
        return any(simples(pedaco) in simples(t) for _, _, t in self.textos())

    def tem_igual(self, texto):
        return any(simples(texto) == simples(t) for _, _, t in self.textos())

    def setas(self):
        """[(x, y, largura, altura)] das setas de retorno: a da tela e, por
        cima, a de cada janelinha aberta."""
        return [tuple(int(v) for v in t.rsplit(":", 1)[1].split(",")) for _, _, t in self.textos()
                if t.startswith("GEO:setaDeRetorno:")]

    def seta_so_desenho(self):
        """A seta da tela é só o desenho, sem texto ao lado (D-V1, correção definitiva do dono, 07/11/2026):
        a área de toque fica quadrada. No celular (T047, pedido do dono de 18/11/2026), a tela NÃO tem a seta (o
        "voltar" do Android faz o mesmo): confere que não há seta nenhuma (sem janelinha aberta)."""
        if CELULAR:
            return not self.setas()
        s = setas_da_tela(self.textos())[0]
        return s is not None and s[2] == s[3]

    def clicar_seta_de_cima(self):
        """A seta de cima (a da janelinha aberta, ou a da tela). No celular, nem a tela (T047) nem a janelinha
        (decisão 1a, 18/11/2026) têm a seta: vai o "voltar" do Android (voltar_android)."""
        if CELULAR and not self.setas():
            self.voltar_android()
            return True
        return super().clicar_seta_de_cima()

    def janelinha_aberta(self, tx=None):
        return any(t.startswith("GEO:fundoDaJanelinha:") for _, _, t in (tx if tx is not None else self.textos()))

    def voltar_android(self):
        """O "voltar" do Android, no desenho do celular da tela virtual. Sem janelinha: a tecla Voltar (Qt.Key_Back),
        que chega ao Keys.onBackPressed do Main, como o botão e o gesto do aparelho. Com uma janelinha aberta: no
        Android, o Qt fecha a janelinha com a tecla Voltar como se fosse o Esc (CloseOnEscape); o Qt do computador só
        faz isso com o Esc. Aqui, então, a tecla Voltar e, se a janelinha não fechar, o Esc (avisado na saída). O
        fechar com o Voltar de verdade é conferido no emulador da CI (android/testar.sh) e no POCO."""
        tx = self.textos_para_clicar()
        if not self.janelinha_aberta(tx):
            tecla_voltar_android()
            return
        tecla_voltar_android()
        time.sleep(0.6)
        if self.janelinha_aberta():
            print("INSTRUMENTAÇÃO: no computador, o Qt não fecha a janelinha com a tecla Voltar (só no Android); "
                  "usei o Esc", flush=True)
            xdo("key", "Escape")

    def onde(self, texto):
        """[(x, y)] de cada texto igual a este."""
        return [(x, y) for x, y, t in self.textos() if simples(t) == simples(texto)]

    def clicar_em(self, x, y):
        xdo("mousemove", str(x), str(y), "click", "1")

    def altura(self):
        """Altura da janela do Rustinho (na tela virtual, sem gerenciador de
        janelas, ela fica no tamanho de partida, não maximizada)."""
        if getattr(self, "_altura", None):
            return self._altura
        s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.p.pid)],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        for janela in s.stdout.split():
            g = subprocess.run(["xdotool", "getwindowgeometry", "--shell", janela],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            d = dict(x.split("=", 1) for x in g.stdout.split() if "=" in x)
            if int(d.get("HEIGHT", "0")) > 300:
                self._altura = int(d["HEIGHT"])
                return self._altura
        return 760

    def clicar(self, texto, comeca=False):
        """No celular (lacuna 14, 16/11/2026): o alvo pode estar fora da janela, abaixo (os quadrados das notificações
        no Início) ou acima. Arrasta até ele aparecer e só então toca; antes, o toque caía fora da janela. No
        computador, como sempre."""
        if not CELULAR:
            return super().clicar(texto, comeca)
        for _ in range(12):
            pontos = [(x, y) for x, y, t in self.textos_para_clicar()
                      if simples(t) == simples(texto) or (comeca and simples(t).startswith(simples(texto)))]
            if not pontos:
                return False
            x, y = pontos[0]
            if 60 <= y < self.altura() - 30:
                xdo("mousemove", str(x), str(y), "click", "1")
                return True
            self.arrastar(para_cima=y >= self.altura() - 30)
        return False

    def arrastar(self, para_cima=True, fracao=0.35):
        """No celular: um arrasto sem impulso (x = 20, dentro da rolagem). Para cima mostra o que está abaixo; para
        baixo, o que está acima."""
        largura, altura = CELULAR_DP
        y0, y1 = (int(altura * 0.75), int(altura * (0.75 - fracao))) if para_cima else \
                 (int(altura * 0.35), int(altura * (0.35 + fracao)))
        xdo("mousemove", "20", str(y0))
        xdo("mousedown", "1")
        for i in range(1, 9):
            xdo("mousemove", "20", str(y0 + (y1 - y0) * i // 8))
            time.sleep(0.03)
        time.sleep(0.15)
        xdo("mouseup", "1")
        time.sleep(0.8)

    def clicar_ultimo(self, texto):
        """O último (mais embaixo) texto igual a este, dentro da janela (lido quando o clique vale: N6 e YVZ4)."""
        pontos = [(x, y) for x, y, t in self.textos_para_clicar()
                  if simples(t) == simples(texto) and 0 <= y < self.altura() - 10]
        if not pontos:
            return False
        x, y = max(pontos, key=lambda p: p[1])
        self.clicar_em(x, y)
        return True

    def _medidas_toque(self, tx):
        medidas = []
        linhas = list(tx)
        if CELULAR:
            linhas.extend(getattr(self, "_medidas", []))
        for _, _, texto in linhas:
            if not texto.startswith("TOQUE:"):
                continue
            partes = texto[6:].split("|")
            if len(partes) != 6:
                continue
            try:
                x, y, largura, altura = (float(v) for v in partes[4].split(","))
            except ValueError:
                continue
            medidas.append({"tipo": partes[0], "componente": partes[1], "classe": partes[2],
                            "nome": partes[3], "retangulo": (x, y, largura, altura), "ativo": partes[5] == "1"})
        return medidas

    @staticmethod
    def _geo(tx, nome):
        prefixo = f"GEO:{nome}:"
        for _, _, texto in tx:
            if texto.startswith(prefixo):
                try:
                    return tuple(float(v) for v in texto[len(prefixo):].split(","))
                except ValueError:
                    return None
        return None

    def ponto_de_toque_seguro(self, texto, tx=None):
        """Centro do controle dentro da janela e abaixo do cabeçalho que não rola.

        --medir-toque fornece os retângulos reais dos controles. No computador,
        as pílulas ficam fora da Flickable; no desenho do celular, elas rolam
        junto com o conteúdo, e só o cabeçalho da tela fica fixo.
        """
        tx = tx if tx is not None else self.textos_para_clicar()
        janela = self._geo(tx, "Main")
        cabecalho = self._geo(tx, "cabecalhoDaTela")
        medidas = self._medidas_toque(tx)
        if not janela or len(janela) != 4 or not cabecalho or len(cabecalho) != 4:
            return None
        wx, wy, ww, wh = janela
        topo = max(wy, cabecalho[1] + cabecalho[3])
        nomes_pilulas = {"Loja", "Este computador", "Vendas", "Crediário", "Impressão",
                         "Simultaneidade", "Fiscal", "Gerente", "Aparência", "Sobre",
                         "Duplicatas", "Histórico", "Caixas", "Backup"}
        if not CELULAR:
            pilulas = [m["retangulo"] for m in medidas
                       if m["tipo"] == "tap" and m["componente"] == "Pilulas" and m["nome"] in nomes_pilulas]
            if pilulas:
                topo = max(topo, *(y + h for _, y, _, h in pilulas))
            elif texto == "Restaurar" and _lista_de_copias(tx):
                # A lista de restauração tem cabeçalho próprio, sem abas.
                vao = vao_da_tela(tx)
                if not vao or not vao["parado"] or not vao["altura"]:
                    return None
                wh = min(wh, vao["corte"] - wy)
            else:
                return None
        direita, base = wx + ww, wy + wh
        acoes = [m["retangulo"] for m in medidas
                 if m["tipo"] == "botao" and m["nome"] == texto and m["ativo"]]
        for x, y, largura, altura in sorted(acoes, key=lambda r: r[1], reverse=True):
            if x >= wx and y >= topo and x + largura <= direita and y + altura <= base:
                return round(x + largura / 2), round(y + altura / 2)
        return None

    def rolar_ate_clicavel(self, texto, x=600, y=500, vezes=25):
        """Rola até o botão inteiro ficar na área de conteúdo, sem usar um corte fixo de pixels."""
        anterior = None
        for _ in range(vezes):
            tx = self.textos_para_clicar()
            ponto = self.ponto_de_toque_seguro(texto, tx)
            if ponto is not None and ponto == anterior:
                return True
            if ponto is not None:
                anterior = ponto
                time.sleep(0.15)
                continue
            janela = self._geo(tx, "Main")
            cabecalho = self._geo(tx, "cabecalhoDaTela")
            medidas = self._medidas_toque(tx)
            if not janela or not cabecalho:
                return False
            topo = max(janela[1], cabecalho[1] + cabecalho[3])
            acoes = [m["retangulo"] for m in medidas
                     if m["tipo"] == "botao" and m["nome"] == texto and m["ativo"]]
            if not acoes:
                direcao = "5"
            else:
                _, ay, _, ah = max(acoes, key=lambda r: r[1])
                if not CELULAR:
                    nomes_pilulas = {"Loja", "Este computador", "Vendas", "Crediário", "Impressão",
                                     "Simultaneidade", "Fiscal", "Gerente", "Aparência", "Sobre",
                                     "Duplicatas", "Histórico", "Caixas", "Backup"}
                    pilulas = [m["retangulo"] for m in medidas
                               if m["tipo"] == "tap" and m["componente"] == "Pilulas"
                               and m["nome"] in nomes_pilulas]
                    if not pilulas:
                        return False
                    topo = max(topo, *(py + ph for _, py, _, ph in pilulas))
                if ay < topo:
                    direcao = "4"  # roda para cima: move o conteúdo para baixo
                elif ay + ah > janela[1] + janela[3]:
                    direcao = "5"  # roda para baixo: move o conteúdo para cima
                else:
                    direcao = "5"
            if CELULAR:
                self.arrastar(para_cima=direcao == "5")
            else:
                xdo("mousemove", str(x), str(y), "click", direcao)
                time.sleep(0.2)
            anterior = None
        return self.ponto_de_toque_seguro(texto) is not None

    def clicar_botao_seguro(self, texto):
        ponto = self.ponto_de_toque_seguro(texto)
        if ponto is None:
            return False
        self.clicar_em(*ponto)
        return True

    def rolar_ate(self, texto, x=600, y=500, vezes=25):
        """Rola (roda do mouse) até o texto ficar dentro da janela."""
        if CELULAR:
            return self._rolar_ate_arrastando(texto, vezes)
        for _ in range(vezes):
            pontos = self.onde(texto)
            if any(60 <= p[1] < self.altura() - 30 for p in pontos):
                return True
            xdo("mousemove", str(x), str(y))
            for _ in range(4):
                xdo("click", "5")
            time.sleep(0.4)
        return any(60 <= p[1] < self.altura() - 30 for p in self.onde(texto))

    def _rolar_ate_arrastando(self, texto, vezes=25):
        """No celular, rolar é arrastar o dedo (a roda do mouse não rolou a tela no desenho do celular, 3ª execução
        do caso 8). O arrasto começa perto da margem esquerda (x = 20, já dentro da rolagem), e sobe 40% da
        altura; nada é tocado no caminho."""
        largura, altura = CELULAR_DP
        def a_vista():
            return any(60 <= p[1] < self.altura() - 30 for p in self.onde(texto))
        for _ in range(vezes):
            if a_vista():
                return True
            # x = 20: dentro da área que rola (a margem da tela no celular é 14; em x = 6, o arrasto caía fora da
            # rolagem e nada rolava: a parte de instrumentação do 8b "inconclusivo", 15/11).
            # 016 (bateria tel78a, 10/12): com o topo da T080 os cartões subiram, e em 75% da altura caía o campo
            # "Filtrar" do Estoque: o arrasto do mouse num campo seleciona texto e não rola (J do clique_no_movimento).
            # O arrasto começa na primeira altura que não cai num campo de texto nem numa lista de escolha.
            x = 20
            campos = [m["retangulo"] for m in self._medidas_toque(self.textos())
                      if m["tipo"] in ("campo", "lista")]
            def livre(yy):
                return not any(cx - 4 <= x <= cx + cw + 4 and cy - 4 <= yy <= cy + ch + 4 for cx, cy, cw, ch in campos)
            y0 = next((int(altura * f) for f in (0.75, 0.82, 0.68, 0.88, 0.6) if livre(int(altura * f))),
                      int(altura * 0.75))
            y1 = y0 - int(altura * 0.4)
            xdo("mousemove", str(x), str(y0))
            xdo("mousedown", "1")
            for i in range(1, 9):
                xdo("mousemove", str(x), str(y0 - (y0 - y1) * i // 8))
                time.sleep(0.03)
            time.sleep(0.15)  # parado antes de soltar: sem o impulso que joga a lista longe
            xdo("mouseup", "1")
            time.sleep(0.6)
        return a_vista()

    def esperar(self, condicao, segundos=8):
        fim = time.time() + segundos
        while time.time() < fim:
            try:
                if condicao():
                    return True
            except RuntimeError:
                pass
            time.sleep(0.5)
        return condicao()

    def arrastar_para_cima(self, fracao=0.3):
        """No celular: um arrasto curto para cima (x = 20, dentro da rolagem), como a pessoa faz para ver inteiro o
        campo que apareceu no pé da tela antes de tocar nele."""
        largura, altura = CELULAR_DP
        y0 = int(altura * 0.75)
        y1 = int(y0 - altura * fracao)
        xdo("mousemove", "20", str(y0))
        xdo("mousedown", "1")
        for i in range(1, 9):
            xdo("mousemove", "20", str(y0 - (y0 - y1) * i // 8))
            time.sleep(0.03)
        xdo("mouseup", "1")
        time.sleep(0.8)

    def digitar(self, texto, rotulo=None):
        if CELULAR:
            self._tocar_no_campo(rotulo)
        xdo("type", "--delay", "70", texto)

    def _tocar_no_campo(self, rotulo=None):
        """No celular, de propósito, o campo não ganha o foco sozinho (Campo.qml, podeFocar: trocar de tela não abre
        o teclado). A pessoa toca no campo antes de digitar; o roteiro faz o mesmo: toca no centro do último campo de
        texto à vista (a janelinha aberta é desenhada por último, então o campo dela vem por último)."""
        campos = []
        self.textos()
        for _, _, t in self._medidas:
            if t.startswith("TOQUE:campo|"):
                partes = t.split("|")
                x, y, w, h = (float(v) for v in partes[4].split(","))
                if partes[5] == "1" and 0 <= y and y + h <= CELULAR_DP[1] and 0 <= x and x + w <= CELULAR_DP[0]:
                    campos.append((round(x + w / 2), round(y + h / 2)))
        if not campos:
            raise RuntimeError("INSTRUMENTAÇÃO: nenhum campo de texto à vista para tocar antes de digitar")
        cx, cy = campos[-1]
        # Lacuna 14 (16/11/2026): com o rótulo, o campo logo abaixo dele (o último campo à vista era o do km, e a placa
        # do caso 6 ia parar lá).
        if rotulo:
            r = [(x, y) for x, y, t in self.textos() if simples(t) == simples(rotulo)]
            if not r:
                raise RuntimeError(f"INSTRUMENTAÇÃO: o rótulo {rotulo!r} não está à vista para achar o campo dele")
            rx, ry = r[0]
            abaixo = sorted((cy2 - ry, abs(cx2 - rx), cx2, cy2) for cx2, cy2 in campos if 0 < cy2 - ry < 90)
            if not abaixo:
                raise RuntimeError(f"INSTRUMENTAÇÃO: nenhum campo logo abaixo do rótulo {rotulo!r}")
            cx, cy = abaixo[0][2], abaixo[0][3]
        xdo("mousemove", str(cx), str(cy), "click", "1")
        time.sleep(0.5)


def confirmar(r, botao):
    """Confirma a janelinha: no computador, o Enter (como a pessoa faz no teclado); no celular, o toque no botão dela
    (o campo não ganha o foco sozinho no celular, e o Enter não chega: lacuna 14, 16/11/2026)."""
    if CELULAR:
        if not r.clicar_ultimo(botao):
            # Lacuna 14 (18/11/2026): onde o botão está (fora da janela ou ausente) e a foto, para classificar.
            raise RuntimeError(f"INSTRUMENTAÇÃO: o botão {botao!r} não está à vista para confirmar "
                               f"(posições {r.onde(botao)}, janela de altura {r.altura()}; foto {r.foto('-sem-botao')})")
        time.sleep(0.4)
    else:
        xdo("key", "Return")


class Placar:
    def __init__(self):
        self.certos = 0
        self.errados = 0
        self.nao_se_aplicam = []
        self.logs = []

    def nao_se_aplica(self, rotulo, motivo):
        """T102 (N6 da 3ª conferência): o caso que não se aplica é dito e contado na linha final (não conta como
        certo nem como errado, e não some do resultado)."""
        print(f"– {rotulo}: não se aplica: {motivo}", flush=True)
        self.nao_se_aplicam.append(rotulo)

    def ok(self, nome, condicao, foto=""):
        condicao = bool(condicao)
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        if condicao:
            self.certos += 1
        else:
            self.errados += 1
        return condicao

    def abrir(self, pasta, tela, props, fotos, nome, medir_toque=False):
        anterior = os.environ.get("RUSTINHO_ARGS_TESTE")
        if medir_toque and not CELULAR:
            args = (anterior or "").split()
            if "--medir-toque" not in args:
                args.append("--medir-toque")
            os.environ["RUSTINHO_ARGS_TESTE"] = " ".join(args)
        try:
            r = Rustinho(pasta, tela, props, fotos, nome)
        finally:
            if medir_toque and not CELULAR:
                if anterior is None:
                    os.environ.pop("RUSTINHO_ARGS_TESTE", None)
                else:
                    os.environ["RUSTINHO_ARGS_TESTE"] = anterior
        self.logs.append(r.saida)
        self.ok(f"{nome}: Rustinho na tela virtual {TELA}, sem Wayland", r.ambiente_ok)
        return r


# ---------------------------------------------------------------------------
# Caso 8: modo seguro → Configurações › Backup (restaurar).
# ---------------------------------------------------------------------------
BOTAO_8 = "Restaurar um backup"


def pilula_do_modo_seguro(r):
    """A pílula do modo seguro, à vista e inteira: a última do vão (0.9.20; dono, 29 e 30/12/2026). Pelo lugar, e não pela
    frase. None, se ela não está lá."""
    tx = r.esperar_vao(lambda t: bool(pilulas_do_vao(t)))
    todas = pilulas_do_vao(tx)
    return todas[-1] if todas and todas[-1]["frase"] and not todas[-1]["cortada"] \
        and dentro_do_vao(todas[-1]["ret"], vao_da_tela(tx)) else None


def tem_o_botao(p):
    return p is not None and p["botao"] is not None and p["botao"][2] == BOTAO_8


def lista_backups(pasta):
    b = os.path.join(pasta, "backups")
    return sorted(n for n in os.listdir(b) if not n.startswith(".")) if os.path.isdir(b) else []


def _lista_de_copias(tx):
    return {"Restaurar uma cópia", "Cópias disponíveis", "Data da cópia", "Abrir outro arquivo…", "Restaurar"} <= {
        texto for _, _, texto in tx}


def _guia_encerrada(r):
    textos = {t for _, _, t in r.textos()}
    return "TESTE_GUIA:" in textos and "TESTE_DESTAQUE_ATIVO:0" in textos and not any(
        "ainda não foi concluída" in t or t.startswith("Pronto.") for t in textos)


def _senha_do_gerente(tx):
    return any(t == "Senha do gerente" and (x, y, "TESTE_ROTULO_COM_FOCO") in tx for x, y, t in tx)


def caso8(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav8-")
    try:
        montar_loja(pasta)
        # Um backup bom, feito pela tela, antes do defeito.
        r = placar.abrir(pasta, "TelaConfiguracoes", {"secao": "backup"}, fotos, "8-0-backup-bom")
        try:
            r.entrar("Ana")
            r.esperar(lambda: r.tem("Fazer backup agora"))
            r.clicar("Fazer backup agora")
            ok("8: backup bom feito antes do defeito", r.esperar(lambda: len(lista_backups(pasta)) > 0, 20), r.foto())
        finally:
            r.fechar()
        db = os.path.join(pasta, "rustinho.db")
        seguro.estragar_lista_livre(db)
        antes = sha(db)
        backups_antes = lista_backups(pasta)

        # 8a. Na entrada, o aviso (no abismo) aparece sem o botão (ninguém dentro).
        r = placar.abrir(pasta, "TelaVender", {}, fotos, "8a-caixa")
        try:
            r.esperar(lambda: pilula_do_modo_seguro(r) is not None, 30)
            fixa = pilula_do_modo_seguro(r)
            ok("8a: na entrada, o aviso do modo seguro aparece", fixa is not None, r.foto("-0"))
            ok("8a: na entrada, sem o botão (ninguém dentro)", not tem_o_botao(fixa) and not r.tem_igual(BOTAO_8), r.foto("-0"))
            r.entrar("Bia")
            f = r.foto("-1")
            vender = r.pilha()
            ok("8a: dentro (caixa), o aviso tem o botão " + BOTAO_8, tem_o_botao(pilula_do_modo_seguro(r)), f)
            r.clicar(BOTAO_8)
            f = r.foto("-2")
            ok("8a: o caixa: pede a senha do gerente", r.esperar(lambda: r.tem(PEDIDO) or r.tem("Liberar")), f)
            ok("8a: antes da senha, Configurações não entra na pilha",
               r.pilha() == vender and not r.tem("Fazer backup agora") and not r.tem("Cópias disponíveis"), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("8a: desistir da senha (Esc) volta à tela de antes", r.esperar(lambda: r.pilha() == vender), f)
            ok("8a: o aviso continua lá", tem_o_botao(pilula_do_modo_seguro(r)), f)
            r.clicar(BOTAO_8)
            if not pedir_consulta(r, ok, "8a", "Simultaneidade"):
                raise AssertionError("faltou a autorização de consulta")
            abriu = r.esperar(lambda: _lista_de_copias(r.textos()) and not r.tem(PEDIDO))
            f = r.foto("-4")
            ok("8a: com a senha, abre a lista de restauração em Simultaneidade › Backup", abriu, f)
            ok("8a: uma Configurações só", r.pilha() == vender + 1, f)
            # O atalho da pílula dá lugar à instrução. Tocar nela não pode empilhar outra tela.
            instrucao = "Modo seguro. Confira a cópia mais nova e toque em Restaurar."
            ok("8a: a guia mostra a instrução no lugar do atalho", r.esperar(lambda: r.tem_igual(instrucao))
               and not r.tem_igual(BOTAO_8), f)
            tocou = r.clicar(instrucao)
            time.sleep(1.5)
            f = r.foto("-5")
            ok("8a: tocar de novo no aviso não empilha outra (sem ciclo)",
               tocou and r.pilha() == vender + 1 and _lista_de_copias(r.textos()), f)
            xdo("key", "Escape")
            f = r.foto("-6")
            ok("8a: Esc volta à tela de antes", r.esperar(lambda: r.pilha() == vender), f)
        finally:
            r.fechar()
        time.sleep(1)
        ok("8a: o banco não mudou (nada gravado)", sha(db) == antes)
        ok("8a: os backups continuam os mesmos", lista_backups(pasta) == backups_antes)

        # 8b. Gerente, pelo Início: há um aviso só, e o botão dele leva ao
        # Backup; restaurar pede confirmação e a senha; nada apagado.
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "8b-gerente", medir_toque=True)
        try:
            r.entrar("Ana")
            f = r.foto("-0")
            inicio = r.pilha()
            fixa = pilula_do_modo_seguro(r)
            ok("8b: no Início, um aviso só, com o botão " + BOTAO_8, tem_o_botao(fixa)
               and sum(1 for p in pilulas_do_vao(r.textos()) if tem_o_botao(p) or p["frase"] == fixa["frase"]) == 1, f)
            r.clicar(BOTAO_8)
            f = r.foto("-1")
            ok("8b: o gerente vai direto ao Backup (sem pedir senha)",
               r.esperar(lambda: _lista_de_copias(r.textos())) and not r.tem(PEDIDO), f)
            ok("8b: a seta é só o desenho e a tela está por cima do Início", r.seta_so_desenho() and r.pilha() == inicio + 1, f)
            visivel = r.rolar_ate_clicavel("Restaurar")
            # O texto e a ação do único botão aparecem no mesmo ponto.
            restaurar = r.onde("Restaurar")
            ok("8b: o backup bom está na lista", visivel and len(restaurar) >= 2 and len(set(restaurar)) == 1
               and any(y == by and x < bx for x, y in r.onde("Trancado") for bx, by in restaurar), r.foto("-2"))
            if not visivel or not r.clicar_botao_seguro("Restaurar"):
                raise AssertionError("o botão Restaurar não está à vista")
            f = r.foto("-3")
            ok("8b: restaurar pede confirmação antes", r.esperar(lambda: r.tem("Restaurar o backup de")), f)
            ok("8b: ainda nada restaurado", sha(db) == antes, f)
            # 0.9.18 (V-4): a confirmação não tem mais "Cancelar"; a seta
            # dela (nome "Voltar", a de cima) desiste, igual ao Esc.
            r.clicar_seta_de_cima()
            time.sleep(1)
            f = r.foto("-4")
            ok("8b: desistir da confirmação (seta) não restaura", not r.tem("Restaurar o backup de") and sha(db) == antes, f)
            if not r.rolar_ate_clicavel("Restaurar") or not r.clicar_botao_seguro("Restaurar"):
                raise AssertionError("o botão Restaurar saiu da área à vista")
            if not r.esperar(lambda: r.tem("Restaurar o backup de")):
                raise AssertionError("não abriu a confirmação de restauração")
            r.clicar("Continuar")
            f = r.foto("-5")
            pediu = r.esperar(lambda: r.tem("Senha de um gerente ou código de recuperação"))
            ok("8b: depois da confirmação, pede a senha de um gerente", pediu, f)
            if not pediu:
                raise AssertionError("faltou o pedido de senha na restauração")
            ok("8b: ainda nada restaurado sem a senha", sha(db) == antes, f)
            time.sleep(0.5)
            if CELULAR:
                # O campo da senha aparece no pé da tela, cortado: a pessoa rola um pouco antes de tocar nele.
                r.arrastar_para_cima()
            r.digitar(SENHA["Ana"])
            xdo("key", "Return")
            f = r.foto("-6")
            ok("8b: restaurado, vai para a entrada (não retoma a operação de antes)",
               r.esperar(lambda: r.pilha() == 1 and r.tem("Ana") and not r.tem("Fazer backup agora"), 60), f)
            entrada = r.textos()
            ok("8b: avisa que restaurou sem recusar a consulta da sessão que acabou",
               _tem(entrada, "restaurado") and not _tem(entrada, "Só o gerente pode abrir as configurações"), f)
            ok("8b: a pilha recomeçou (entrada)", inicio is not None and r.pilha() == 1, f)
        finally:
            r.fechar()
        depois = lista_backups(pasta)
        ok("8b: nenhum backup apagado", all(b in depois for b in backups_antes), str(sorted(set(backups_antes) - set(depois))))
        ok("8b: o banco foi trocado pelo backup (só depois da senha)", sha(db) != antes)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# Caso 5: transferência entre contas sem conta de destino.
# ---------------------------------------------------------------------------
def campo_com(r, texto):
    """O campo (texto mostrado) existe com este conteúdo."""
    return r.tem_igual(texto)


def caso5(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav5-")
    try:
        montar_loja(pasta)
        ativas = ler(pasta, "SELECT nome FROM conta_loja WHERE ativo = 1")
        if len(ativas) > 1:
            por_fora(pasta, "UPDATE conta_loja SET ativo = 0 WHERE id <> 'caixa-geral'")
        ok("5: a loja começa com uma conta só", len(ler(pasta, "SELECT 1 FROM conta_loja WHERE ativo = 1")) == 1)
        movimentos = lambda: ler(pasta, "SELECT COUNT(*) FROM movimento_conta")[0][0]  # noqa: E731
        antes = movimentos()
        r = placar.abrir(pasta, "TelaFinanceiro", {"secao": "contas"}, fotos, "5-transferir")
        try:
            r.entrar("Ana")
            # Lacuna 14 (18/11/2026): no celular, Contas da loja mostra uma parte
            # por vez (pílulas Contas e Extrato) e o Transferir fica no Extrato.
            # Sem trocar de parte, o roteiro não achava o botão (não é defeito).
            if CELULAR:
                r.esperar(lambda: r.tem_igual("Extrato"))
                r.clicar("Extrato")
            ok("5: o botão Transferir está à vista", r.esperar(lambda: r.tem_igual("Transferir")))
            pilha = r.pilha()
            r.clicar("Transferir")
            f = r.foto("-1")
            ok("5: sem outra conta, a transferência mostra o botão Cadastrar conta",
               r.esperar(lambda: r.tem_igual("Cadastrar conta")), f)
            ok("5: e diz que o que foi digitado continua", r.tem("o que você já digitou aqui continua"), f)
            ok("5: o botão Transferir fica desligado (não há destino)", r.tem("Transferir de Caixa geral"), f)
            # O que a pessoa já digitou: valor e observação. No celular, o roteiro toca no campo antes de digitar
            # (sem rótulo, no último campo à vista: o valor caía na observação); com o rótulo, no campo certo
            # (lacuna 14, 18/11/2026). No computador o rótulo não muda nada (o Tab, como sempre).
            r.digitar("123,45", rotulo="Valor")
            xdo("key", "Tab")
            xdo("key", "Tab")
            time.sleep(0.3)
            r.digitar("Deposito do cofre", rotulo="Observação (opcional)")
            time.sleep(0.5)
            f = r.foto("-2")
            ok("5: valor e observação digitados", campo_com(r, "123,45") and campo_com(r, "Deposito do cofre"), f)
            # Desistir do cadastro (Esc): volta à transferência como estava.
            r.clicar("Cadastrar conta")
            f = r.foto("-3")
            # O abismo (dono, 30/12/2026): o cadastro toma o lugar da transferência no mesmo vão, e ela espera sem aparecer.
            # Que ela continua por baixo, com o que foi digitado, quem prova é o Esc logo a seguir.
            abriu = r.esperar(lambda: r.tem("Nova conta da loja"))
            errado = janelinha_no_vao(r.esperar_vao(lambda t: janelinha_no_vao(t) == ""))
            ok("5: abre o cadastro da conta nova no lugar da transferência, no vão",
               abriu and not errado and not r.tem("Transferir de Caixa geral"), f"{f} {errado}")
            xdo("key", "Escape")
            time.sleep(1)
            f = r.foto("-4")
            ok("5: desistir do cadastro (Esc) volta à transferência, sem perder nada",
               not r.tem("Nova conta da loja") and r.tem("Transferir de Caixa geral")
               and campo_com(r, "123,45") and campo_com(r, "Deposito do cofre"), f)
            ok("5: nada cadastrado ao desistir", len(ler(pasta, "SELECT 1 FROM conta_loja")) == len(ler(pasta, "SELECT 1 FROM conta_loja WHERE id = 'caixa-geral'")) + max(0, len(ativas) - 1))
            # Cadastrar de verdade.
            r.clicar("Cadastrar conta")
            r.esperar(lambda: r.tem("Nova conta da loja"))
            time.sleep(0.5)
            r.digitar("Banco Teste", rotulo="Nome")
            time.sleep(0.3)
            r.clicar("Salvar")
            f = r.foto("-5")
            ok("5: salvou a conta nova e voltou à transferência",
               r.esperar(lambda: not r.tem("Nova conta da loja") and r.tem("Transferir de Caixa geral")), f)
            ok("5: a conta nova já está escolhida como destino", r.tem_igual("Banco Teste"), f)
            ok("5: valor e observação continuam", campo_com(r, "123,45") and campo_com(r, "Deposito do cofre"), f)
            ok("5: a origem não mudou (Caixa geral)", r.tem("Transferir de Caixa geral"), f)
            ok("5: o botão Cadastrar conta sumiu (já há destino)", not r.tem_igual("Cadastrar conta"), f)
            ok("5: a conta nova está gravada", len(ler(pasta, "SELECT 1 FROM conta_loja WHERE nome = 'Banco Teste'")) == 1)
            ok("5: nada transferido sozinho depois de cadastrar", movimentos() == antes)
            ok("5: nenhuma tela empilhada (sem ciclo)", r.pilha() == pilha, f)
            if CELULAR:
                # Lacuna 14 (18/11/2026): no celular, o Transferir da página (por baixo do véu) fica mais embaixo que
                # o da janelinha; o da janelinha é o último na ordem da tela (desenhado por cima).
                x, y = r.onde("Transferir")[-1]
                r.clicar_em(x, y)
            else:
                r.clicar_ultimo("Transferir")
            f = r.foto("-6")
            ok("5: só o clique em Transferir transfere",
               r.esperar(lambda: movimentos() > antes and not r.tem("Transferir de Caixa geral")), f)
            destino = ler(pasta, "SELECT m.valor FROM movimento_conta m JOIN conta_loja c ON c.id = m.conta_id "
                                 "WHERE c.nome = 'Banco Teste'")
            ok("5: R$ 123,45 na conta nova", destino == [(12345,)], str(destino))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# Caso 4: etiquetas bloqueadas por código ambíguo.
# ---------------------------------------------------------------------------
def caso4(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav4-")
    try:
        montar_loja(pasta)
        compra = ler(pasta, "SELECT id FROM compra ORDER BY rowid LIMIT 1")[0][0]
        itens = ler(pasta, "SELECT DISTINCT i.produto_id, p.nome FROM compra_item i JOIN produto p ON p.id = i.produto_id "
                           "WHERE i.compra_id = ? ORDER BY i.ordem", compra)
        travada_id, travada = itens[0]
        filtro_codigo = ler(pasta, "SELECT codigo FROM produto WHERE nome = 'Filtro de óleo'")[0][0]
        # O código da primeira peça da compra passa a ser também o do filtro
        # (como dois caixas que deram o mesmo código).
        por_fora(pasta, f"UPDATE produto SET codigo = '{filtro_codigo}' WHERE id = '{travada_id}'")
        codigo = lambda pid: ler(pasta, "SELECT codigo FROM produto WHERE id = ?", pid)[0][0]  # noqa: E731
        impresso = lambda: ler(pasta, "SELECT COUNT(*) FROM config WHERE chave = 'etiqueta_modelo'")[0][0]  # noqa: E731
        ok("4: a peça da compra ficou com o código de outra", codigo(travada_id) == filtro_codigo)
        r = placar.abrir(pasta, "TelaEtiquetas", {"compraId": compra}, fotos, "4-etiquetas")
        try:
            r.entrar("Ana")
            f = r.foto("-0")
            r.esperar(lambda: r.tem("Não saem agora"))
            f = r.foto("-1")
            etiquetas = r.pilha()
            ok("4: a peça bloqueada fica à parte (Não saem agora), com o nome", r.tem("Não saem agora") and r.tem(travada), f)
            ok("4: com a causa (o código leva a outra peça)", r.tem("também é da peça") and r.tem("Filtro de óleo"), f)
            # 0.9.20-dev.4: os cadastros repetidos têm lugar próprio, em Duplicatas, no assistente de XML.
            ok("4: e a parte certa (Assistente de XML › Duplicatas)", r.tem("Assistente de XML › Duplicatas"), f)
            ok("4: as opções Ver duplicatas e Abrir a peça", r.tem_igual("Ver duplicatas") and r.tem_igual("Abrir a peça"), f)
            outras = [n for _, n in itens[1:]]
            ok("4: as outras peças da compra estão na lista", all(r.tem(n) for n in outras), f)
            lista_antes = sorted(t for _, _, t in r.textos() if simples(t).endswith("etiq.") or "etiqueta" in simples(t))
            # Ver duplicatas e voltar sem resolver: continua bloqueada.
            r.clicar("Ver duplicatas")
            f = r.foto("-2")
            ok("4: Ver duplicatas abre Duplicatas (códigos das peças)",
               r.esperar(lambda: r.tem("Códigos das peças") and r.tem_igual("Dar código novo")), f)
            ok("4: Duplicatas por cima das Etiquetas (uma só)", r.pilha() == etiquetas + 1, f)
            ok("4: a seta é só o desenho", r.seta_so_desenho(), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("4: Esc volta às Etiquetas", r.esperar(lambda: r.pilha() == etiquetas), f)
            ok("4: sem resolver, continua bloqueada (nada liberado)",
               r.tem("Não saem agora") and r.tem("também é da peça") and codigo(travada_id) == filtro_codigo, f)
            lista_depois = sorted(t for _, _, t in r.textos() if simples(t).endswith("etiq.") or "etiqueta" in simples(t))
            ok("4: a lista de etiquetas continua igual", lista_antes == lista_depois, f)
            # Abrir a peça e voltar.
            r.clicar("Abrir a peça")
            f = r.foto("-4")
            ok("4: Abrir a peça abre o cadastro da peça", r.esperar(lambda: r.pilha() == etiquetas + 1 and r.tem(travada)), f)
            ok("4: na peça, a seta é só o desenho", r.seta_so_desenho(), f)
            xdo("key", "Escape")
            f = r.foto("-5")
            ok("4: Esc volta às Etiquetas, ainda bloqueada",
               r.esperar(lambda: r.pilha() == etiquetas) and r.tem("Não saem agora"), f)
            # Resolver em Duplicatas: código novo para a peça da compra.
            r.clicar("Ver duplicatas")
            r.esperar(lambda: r.tem_igual("Dar código novo"))
            r.rolar_ate(travada)
            nome = [(x, y) for x, y, t in r.textos() if simples(t).startswith(simples(travada))]
            botoes = r.onde("Dar código novo")
            if nome and botoes:
                y = nome[0][1]
                bx, by = min(botoes, key=lambda b: abs(b[1] - y))
                r.clicar_em(bx, by)
            f = r.foto("-6")
            ok("4: o gerente deu código novo à peça (em Duplicatas)",
               r.esperar(lambda: codigo(travada_id) != filtro_codigo), f)
            ok("4: o código do filtro não mudou", codigo(ler(pasta, "SELECT id FROM produto WHERE nome = 'Filtro de óleo'")[0][0]) == filtro_codigo)
            xdo("key", "Escape")
            f = r.foto("-7")
            ok("4: de volta às Etiquetas", r.esperar(lambda: r.pilha() == etiquetas), f)
            ok("4: resolvida, sai das bloqueadas e volta para a lista",
               r.esperar(lambda: not r.tem_igual("Não saem agora") and r.tem_igual(travada)), f)
            # Desde a T051 o aviso novo espera na fila o anterior sair (4 s): o "ganhou um código novo" vem antes.
            ok("4: avisa que já pode sair", r.esperar(lambda: r.tem("já pode sair"), 12), r.foto("-8"))
            ok("4: as outras continuam na lista", all(r.tem(n) for n in outras), f)
            ok("4: nada impresso sem clique", impresso() == 0)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# Caso 6: rascunho de OS bloqueado por um caixa desatualizado.
# ---------------------------------------------------------------------------
TITULO_6 = "Atualize o Rustinho para guardar o rascunho da ordem de serviço"


# A placa do caso 6. Antes era "ABC1D23", o mesmo texto da dica do campo vazio: "com a placa digitada" passava mesmo
# sem nada digitado (achado na 1ª rodada do celular, 16/11/2026).
PLACA = "QRS4T56"


def caso6(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav6-")
    try:
        # O segundo caixa pertence à loja da Beta e ainda não confirmou a versão.
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_CAIXA_ANTIGO": "1"}, "montar_loja_de_teste")
        [(chave,)] = ler(pasta, "SELECT chave FROM caixa_aprovacao WHERE json_extract(json, '$.loja.nome') = 'Caixa 2'")
        rascunhos = lambda: ler(pasta, "SELECT COUNT(*) FROM ordem_servico WHERE situacao = 'rascunho'")[0][0]  # noqa: E731

        def preencher_e_sair(r):
            r.esperar(lambda: r.tem("Nova OS"))
            time.sleep(0.8)
            r.digitar(PLACA, rotulo="Placa")
            time.sleep(0.5)
            xdo("key", "Escape")
            r.esperar(lambda: r.tem("Sair da OS?"))
            r.clicar_ultimo("Salvar rascunho")
            return r.esperar(lambda: r.tem("Rascunho novo está bloqueado"))

        # 6b. Caixa (Bia): Ver caixas pede a senha; desistir volta à OS.
        r = placar.abrir(pasta, "TelaOrdem", {}, fotos, "6b-caixa")
        try:
            r.entrar("Bia")
            os_pilha = r.pilha()
            ok("6b: salvar rascunho bloqueado mostra o motivo na saída", preencher_e_sair(r), r.foto("-1"))
            r.clicar("Ver caixas")
            f = r.foto("-2")
            ok("6b: Ver caixas pede a senha do gerente (Simultaneidade)",
               r.esperar(lambda: r.tem(PEDIDO) or r.tem("Liberar")), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("6b: desistir da senha volta à OS", r.esperar(lambda: r.pilha() == os_pilha and r.tem("Nova OS")), f)
            ok("6b: com a placa digitada", r.tem(PLACA), f)
            ok("6b: desistir apaga a frase e a luz da guia", r.esperar(lambda: _guia_encerrada(r)), f)
            ok("6b: nenhum rascunho salvo", rascunhos() == 0)
        finally:
            r.fechar()

        # 6a. Gerente (Ana): opções, desistência, resolução e volta.
        r = placar.abrir(pasta, "TelaOrdem", {}, fotos, "6a-gerente")
        try:
            r.entrar("Ana")
            os_pilha = r.pilha()
            ok("6a: salvar rascunho bloqueado mostra o motivo na saída", preencher_e_sair(r), r.foto("-1"))
            f = r.foto("-1")
            # 0.9.18 (V-4): o "Continuar sem rascunho" (só fechava) virou a
            # seta da janelinha (nome "Voltar"), igual ao Esc.
            ok("6a: opções: Ver caixas, a seta (continuar sem rascunho), Sair sem salvar",
               r.tem_igual("Ver caixas") and len(r.setas()) == (0 if CELULAR else 2) and r.tem_igual("Sair sem salvar"), f)
            ok("6a: o motivo diz o caixa e o lugar", r.tem("Caixa 2") and r.tem("Simultaneidade › Caixas"), f)
            ok("6a: nada mudou de tela sozinho", r.pilha() == os_pilha, f)
            r.clicar_seta_de_cima()
            time.sleep(1)
            f = r.foto("-2")
            ok("6a: a seta da janelinha volta à OS, com o que foi digitado",
               not r.tem("Sair da OS?") and r.tem(PLACA) and r.pilha() == os_pilha, f)
            xdo("key", "Escape")
            r.esperar(lambda: r.tem("Sair da OS?"))
            r.clicar_ultimo("Salvar rascunho")
            r.esperar(lambda: r.tem_igual("Ver caixas"))
            r.clicar("Ver caixas")
            f = r.foto("-3")
            ok("6a: Ver caixas leva a Simultaneidade › Caixas com a orientação",
               r.esperar(lambda: r.tem(TITULO_6) and r.tem("Versão dos caixas")), f)
            ok("6a: o caixa que bloqueia aparece (Caixa 2)", r.tem("Caixa 2"), f)
            ok("6a: a seta é só o desenho", r.seta_so_desenho(), f)
            ok("6a: uma tela por cima da OS (sem ciclo)", r.pilha() == os_pilha + 1, f)
            xdo("key", "Escape")
            f = r.foto("-4")
            ok("6a: desistir (Esc) volta à OS", r.esperar(lambda: r.pilha() == os_pilha and r.tem(PLACA)), f)
            ok("6a: desistir apaga a frase e a luz da guia", r.esperar(lambda: _guia_encerrada(r)), f)
            ok("6a: nenhum rascunho salvo", rascunhos() == 0)
            # Resolver: o gerente retira o caixa da loja (com motivo).
            xdo("key", "Escape")
            r.esperar(lambda: r.tem("Sair da OS?"))
            r.clicar_ultimo("Salvar rascunho")
            r.esperar(lambda: r.tem_igual("Ver caixas"))
            r.clicar("Ver caixas")
            r.esperar(lambda: r.tem(TITULO_6))
            r.rolar_ate("Retirar da loja")
            r.clicar_ultimo("Retirar da loja")
            r.esperar(lambda: r.tem("Retirar Caixa 2 da loja?"))
            time.sleep(0.5)
            r.digitar("Computador vendido")
            time.sleep(0.3)
            f = r.foto("-5")
            ok("6a: retirar pede o motivo (decisão do gerente)", r.tem("Computador vendido"), f)
            ok("6a: ainda nenhum rascunho", rascunhos() == 0)
            xdo("key", "Return")
            # 010 (T006a; verificado na T019): na loja da Beta, a retirada é assinada pela conta do gerente: o
            # Rustinho pede a senha dele para concluir (e a confere no cadeado, fora da linha da tela).
            if not ok("6a: a retirada pede a senha do gerente", r.esperar(lambda: r.tem("Confirme com a senha do gerente")
                      and _senha_do_gerente(r.textos()), 8), r.foto("-5b")):
                return
            time.sleep(0.3)
            r.digitar(SENHA["Ana"])
            xdo("key", "Return")
            f = r.foto("-6")
            ok("6a: resolvido, volta à OS (o núcleo confirmou)",
               r.esperar(lambda: r.pilha() == os_pilha and r.tem("Sair da OS?"), 12), f)
            ok("6a: a guia confirma que já pode continuar", r.esperar(lambda: r.tem("TESTE_GUIA:Pronto. Pode continuar.")), f)
            ok("6a: a saída abre de novo com Salvar rascunho", r.tem_igual("Salvar rascunho") and not r.tem_igual("Ver caixas"), f)
            ok("6a: o rascunho NÃO foi salvo sozinho", rascunhos() == 0)
            ok("6a: o caixa foi retirado", ler(pasta, "SELECT COUNT(*) FROM caixa_retirada_chave WHERE chave = ?", chave) == [(1,)])
            r.clicar_ultimo("Salvar rascunho")
            f = r.foto("-7")
            ok("6a: com o clique, o rascunho é salvo (com a placa)",
               r.esperar(lambda: rascunhos() == 1) and ler(pasta, "SELECT placa FROM ordem_servico WHERE situacao = 'rascunho'") == [(PLACA,)], f)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# Caso 9 (conferência): os links das notificações do Início.
# ---------------------------------------------------------------------------
def caso9(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav9-")
    try:
        montar_loja(pasta, avisos=True)
        # Backup: começou há 10 dias e nunca teve um (notificação de atenção).
        por_fora(pasta, "INSERT OR REPLACE INTO config (chave, valor) VALUES "
                        "('backup_desde', strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-10 days'))")
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "9-gerente")
        try:
            r.entrar("Ana")
            inicio = r.pilha()
            f = r.foto("-0")
            # 0.9.20: cada notificação é uma pílula do vão, com a frase (avisos.rs) e o botão que leva ao lugar dela.
            conflito, outra_loja, sem_copia = "diferença entre caixas", "é de outra loja", "não guardou nenhuma cópia"
            tx = r.esperar_vao(lambda t: pilula_com(t, sem_copia) is not None)
            ok("9: Início com as notificações (a diferença entre caixas, o caixa de outra loja e a cópia)",
               all(pilula_com(tx, frase) for frase in (conflito, outra_loja, sem_copia)), f)
            for frase, parte, texto in [(conflito, "9a", "Diferenças entre caixas"),
                                        (outra_loja, "9c", "Segurança dos caixas")]:
                clicou = r.clicar_na_pilula(frase)
                ok(f"{parte}: a notificação vem à vista com o botão Ver", clicou == "Ver", f"{r.foto('-' + parte + 'p')} {clicou}")
                f = r.foto("-" + parte)
                ok(f"{parte}: o botão abre a parte certa ({texto})",
                   r.esperar(lambda: r.tem(texto) and r.pilha() == inicio + 1), f)
                ok(f"{parte}: a seta é só o desenho", r.seta_so_desenho(), f)
                xdo("key", "Escape")
                ok(f"{parte}: Esc volta ao Início", r.esperar(lambda: r.pilha() == inicio), r.foto("-" + parte + "v"))
            clicou = r.clicar_na_pilula(sem_copia, "outro")
            f = r.foto("-9d")
            ok("9d: a cópia que falta tem dois botões: Fazer agora e Ver", clicou == "Ver", f"{f} {clicou}")
            ok("9d: Ver abre a parte Backup",
               r.esperar(lambda: r.tem("Fazer backup agora") and r.pilha() == inicio + 1), f)
            xdo("key", "Escape")
            ok("9d: Esc volta ao Início", r.esperar(lambda: r.pilha() == inicio), r.foto("-9dv"))
        finally:
            r.fechar()
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "9-caixa")
        try:
            r.entrar("Bia")
            inicio = r.pilha()
            clicou = r.clicar_na_pilula(sem_copia, "outro")
            f = r.foto("-1")
            ok("9d (caixa): pede a senha do gerente", clicou == "Ver" and r.esperar(lambda: r.tem(PEDIDO)), f)
            errado = janelinha_no_vao(r.esperar_vao(lambda t: janelinha_no_vao(t) == ""))
            ok("9d (caixa): a senha é pedida no vão", not errado, f"{f} {errado}")
            ok("9d (caixa): sem o recado do backup por trás da senha",
               not r.tem("Só o gerente pode: backup") and not r.tem("Autorize: "), f)
            xdo("key", "Escape")
            ok("9d (caixa): desistir volta ao Início", r.esperar(lambda: r.pilha() == inicio), r.foto("-2"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# Caso 7 (dev3.3): operação com dinheiro de um registro inconsistente.
# ---------------------------------------------------------------------------
TITULO_7 = "Este registro não confere entre os caixas"


def pedir_consulta(r, ok, caso, parte, cancelar=False):
    pedido = f"{parte}: {PEDIDO}"
    abriu = r.esperar(lambda: r.tem(pedido) and r.tem_igual("Liberar"))
    if not ok(f"{caso}: {parte} pede autorização antes de mostrar o registro",
              abriu and not r.tem_igual("Aceitar como está") and not r.tem("Cópias disponíveis"), r.foto(f"-{caso}-{parte.split()[0]}")):
        return False
    if cancelar:
        xdo("key", "Escape")
    else:
        if not CELULAR and not r.esperar(lambda: _senha_do_gerente(r.textos())):
            return False
        r.digitar(SENHA["Ana"])
        xdo("key", "Return")
    return True


def autorizar_registro_na_guia(r, ok, caso):
    """A consulta de Simultaneidade já inclui a abertura de Configurações."""
    if not pedir_consulta(r, ok, caso, "Simultaneidade"):
        return False
    # A orientação pode estar visível atrás do pedido de senha.
    return ok(f"{caso}: as consultas liberam a guia sem aceitar o registro",
              r.esperar(lambda: not r.tem(PEDIDO) and r.tem(TITULO_7) and r.tem_igual("Aceitar como está")),
              r.foto("-consulta-liberada"))


def caso7(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav7-")
    try:
        montar_loja(pasta)
        # O caixa aberto, uma parcela do Zé e a prova de que ela ficou
        # inconsistente (sem troca de dados no teste: nada recalcula a lista).
        por_fora(pasta, """
            INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, aberto_por, valor_inicial)
              SELECT 'sessao-nav7', valor, 'Caixa 1', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                     (SELECT id FROM usuario WHERE nome = 'Ana'), 0
                FROM config WHERE chave = 'dispositivo_id';
            INSERT INTO conta_receber (id, cliente_id, descricao, valor, vencimento, criado_em, dispositivo)
              SELECT 'cr-nav7', id, 'Caderno', 5000, date('now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                     (SELECT valor FROM config WHERE chave = 'dispositivo_id')
                FROM pessoa WHERE nome = 'Zé da Oficina';
            INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
              VALUES ('conta_receber', '["cr-nav7"]', 'pessoa', '["sumiu"]', 'inconsistente',
                      '2026-01-01T00:00:00Z', 'log');""")
        ze = ler(pasta, "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'")[0][0]
        # A loja de teste já tem recebimentos: conta a partir do que existe.
        ja_havia = ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0]
        recebimentos = lambda: ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0] - ja_havia  # noqa: E731
        valores = {}

        def dinheiro(r):
            """Os valores em dinheiro à vista (os da janelinha do recebimento)."""
            return sorted(t for _, _, t in r.textos() if re.fullmatch(r"(R\$ )?[\d.]+,\d\d", t.strip()))

        def receber(r):
            r.clicar("Receber tudo")
            r.esperar(lambda: r.tem("Receber de"))
            time.sleep(0.6)
            valores["antes"] = dinheiro(r)
            confirmar(r, "Receber")
            return r.esperar(lambda: r.tem_igual("Ver o registro"))

        r = placar.abrir(pasta, "TelaReceber", {"clienteInicial": ze}, fotos, "7-gerente", medir_toque=True)
        try:
            r.entrar("Ana")
            r.esperar(lambda: r.tem("Receber tudo"))
            base_pilha = r.pilha()
            f = r.foto("-1")
            ok("7: receber o registro inconsistente mostra o motivo e Ver o registro", receber(r), f)
            f = r.foto("-2")
            ok("7: o motivo diz o lugar (Simultaneidade › Caixas) e que a operação não foi feita",
               r.tem("Simultaneidade › Caixas") and r.tem("não foi feita"), f)
            errado = janelinha_no_vao(r.esperar_vao(lambda t: janelinha_no_vao(t) == ""))
            ok("7: o motivo abre no vão, no lugar da janelinha do recebimento", not errado and not r.tem("Receber de"),
               f"{f} {errado}")
            ok("7: nada mudou de tela sozinho", r.pilha() == base_pilha, f)
            ok("7: nada recebido", recebimentos() == 0)
            r.clicar("Ver o registro")
            f = r.foto("-3")
            ok("7: Ver o registro leva a Simultaneidade › Caixas com a orientação",
               r.esperar(lambda: r.tem(TITULO_7)), f)
            ok("7: o registro aparece, com Aceitar como está", r.rolar_ate("Aceitar como está"), f)
            ok("7: uma tela por cima do Receber (sem ciclo)", r.pilha() == base_pilha + 1, f)
            ok("7: a seta é só o desenho", r.seta_so_desenho(), f)
            ok("7: a janelinha do recebimento fechou", not r.tem("Receber de"), f)
            xdo("key", "Escape")
            f = r.foto("-4")
            ok("7: desistir (Esc) volta ao Receber com a janelinha reaberta",
               r.esperar(lambda: r.pilha() == base_pilha and r.tem("Receber de")), f)
            ok("7: com os valores de antes", bool(valores["antes"]) and dinheiro(r) == valores["antes"],
               f"{f} antes={valores['antes']} depois={dinheiro(r)}")
            ok("7: desistir apaga a frase e a luz da guia", r.esperar(lambda: _guia_encerrada(r)), f)
            ok("7: nada recebido", recebimentos() == 0)
            # Resolver: o gerente aceita como está (com motivo).
            confirmar(r, "Receber")
            r.esperar(lambda: r.tem_igual("Ver o registro"))
            r.clicar("Ver o registro")
            r.esperar(lambda: r.tem(TITULO_7))
            # T034 da 005 (CI 45881659968, Qt 6.8.3): o clique logo depois de a guia chegar (a rolagem ainda andando) só
            # parava a rolagem, e a pergunta não abria; é o mesmo caso da s7 do telas_c8_rerevisao2. Agora espera o que
            # o programa diz (o destaque assentado e nada se movendo), rola, espera parar e confere que a pergunta abriu.
            def assentada():
                tx = {t for _, _, t in r.textos()}
                return "TESTE_DESTAQUE_ATIVO:1" in tx and "TESTE_MOVIMENTO_ATIVO:0" in tx
            esperou = time.time()
            ok("7: a guia assenta (destaque ativo, nada se movendo) em até 30 s", r.esperar(assentada, 30))
            print(f"MEDIDA 7: a guia assentada {time.time() - esperou:.1f} s depois de chegar", flush=True)
            r.rolar_ate_clicavel("Aceitar como está")
            ok("7: depois de rolar, a tela para em até 15 s",
               r.esperar(lambda: "TESTE_MOVIMENTO_ATIVO:0" in {t for _, _, t in r.textos()}, 15))
            ponto = r.ponto_de_toque_seguro("Aceitar como está")
            ok("7: o botão fica na área de conteúdo, abaixo das pílulas fixas", ponto is not None, r.foto("-4a"))
            if ponto is not None:
                r.clicar_em(*ponto)
            ok("7: a pergunta abre em Configurações › Caixas",
               r.esperar(lambda: r.tem("Aceitar como está?") and r.tem("Segurança dos caixas")), r.foto("-4b"))
            time.sleep(0.5)
            r.digitar("Caixa de origem perdido")
            time.sleep(0.3)
            f = r.foto("-5")
            ok("7: aceitar pede o motivo (decisão do gerente)", r.tem("Caixa de origem perdido"), f)
            ok("7: ainda nada recebido", recebimentos() == 0)
            # Lacuna 14 (18/11/2026): o botão da janelinha do motivo é "Aceitar"; no celular, tocar em
            # "Aceitar como está" tocava no botão da página, por baixo do véu, e nada acontecia.
            confirmar(r, "Aceitar" if CELULAR else "Aceitar como está")
            f = r.foto("-6")
            ok("7: resolvido, volta ao Receber (o núcleo confirmou), com a janelinha",
               r.esperar(lambda: r.pilha() == base_pilha and r.tem("Receber de"), 12), f)
            ok("7: a guia confirma que já pode continuar", r.esperar(lambda: r.tem("TESTE_GUIA:Pronto. Pode continuar.")), f)
            ok("7: o recebimento NÃO foi feito sozinho", recebimentos() == 0)
            ok("7: o registro ficou aceito pelo gerente",
               ler(pasta, "SELECT estado FROM sync_referencia WHERE chave = '[\"cr-nav7\"]'") == [("aceito",)])
            confirmar(r, "Receber")
            f = r.foto("-7")
            ok("7: com o clique, recebe", r.esperar(lambda: recebimentos() == 1), f)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# ---------------------------------------------------------------------------
# 9b, 9e e 10b (dev3.3).
# ---------------------------------------------------------------------------
AGORA = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')"
DISPOSITIVO = "(SELECT valor FROM config WHERE chave = 'dispositivo_id')"


def caso9b(placar, fotos):
    """Duplicatas → "Ver no histórico" filtra pelo registro do conflito (ligação inequívoca); "Ver tudo"; a seta e o
    Esc voltam (sem botão de texto que só volta); nada é gravado e só o Histórico fica por cima."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav9b-")
    try:
        montar_loja(pasta)
        por_fora(pasta, "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando) "
                        "SELECT 'produto', json_array(id), 'v1', 'v2', 'caixa-2', datetime('now') FROM produto "
                        "ORDER BY criado_em LIMIT 1")
        conflitos = lambda: ler(pasta, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL")[0][0]  # noqa: E731
        antes = conflitos()
        # 0.9.20-dev.4: Duplicatas saiu das Configurações e tem tela própria.
        r = placar.abrir(pasta, "TelaDuplicatas", {}, fotos, "9b-gerente")
        try:
            r.entrar("Ana")
            ok("9b: Duplicatas mostra o conflito com Ver no histórico",
               r.esperar(lambda: r.rolar_ate("Ver no histórico")), r.foto("-1"))
            base_pilha = r.pilha()
            r.clicar("Ver no histórico")
            f = r.foto("-2")
            ok("9b: o Histórico mostra só o registro do conflito",
               r.esperar(lambda: r.tem("Só o que aconteceu com este registro")), f)
            ok("9b: com o evento do cadastro da peça", r.tem("cadastrou a peça"), f)
            # 0.9.20-dev.4: o Histórico continua nas Configurações, e Duplicatas é uma tela à parte: uma por cima da outra.
            ok("9b: uma tela por cima das Duplicatas (sem ciclo)", r.pilha() == base_pilha + 1, f)
            ok("9b: sem botão de texto que só volta (a seta faz isso)", not r.tem("Voltar às") and r.seta_so_desenho(), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("9b: o Esc volta à lista das Duplicatas",
               r.esperar(lambda: r.pilha() == base_pilha and r.tem_igual("Ver no histórico")), f)
            r.rolar_ate("Ver no histórico")
            r.clicar("Ver no histórico")
            r.esperar(lambda: r.tem_igual("Ver tudo"))
            r.clicar("Ver tudo")
            f = r.foto("-4")
            ok("9b: Ver tudo tira o filtro do registro",
               r.esperar(lambda: not r.tem("Só o que aconteceu com este registro")), f)
            ok("9b: nada foi resolvido nem gravado", conflitos() == antes)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def caso9e(placar, fotos):
    """Início → a notificação Fiscal (UF/CNPJ faltando numa loja com nota de compra) → "Informar UF e CNPJ" leva
    à Loja pela guia; desistir volta ao Início sem gravar. (Salvar e voltar é o mesmo requisito do caso 3,
    conferido em telas_navegacao_etapa1.py, F.)"""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav9e-")
    try:
        montar_loja(pasta)
        com_xml = ler(pasta, "SELECT COUNT(*) FROM compra WHERE xml <> ''")[0][0]
        if not com_xml:
            por_fora(pasta, "UPDATE compra SET xml = '<nfe/>' WHERE id = (SELECT id FROM compra LIMIT 1)")
        cnpj = lambda: ler(pasta, "SELECT COALESCE((SELECT valor FROM config WHERE chave = 'loja_cnpj'), '')")[0][0]  # noqa: E731
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "9e-gerente")
        try:
            r.entrar("Ana")
            inicio = r.pilha()
            if not r.tem_igual("Informar UF e CNPJ"):
                r.clicar("Fiscal")
            f = r.foto("-1")
            ok("9e: a notificação Fiscal oferece Informar UF e CNPJ", r.esperar(lambda: r.tem_igual("Informar UF e CNPJ")), f)
            ok("9e: não sugere emissão", r.tem("não emite nota fiscal") or not r.tem("emitir"), f)
            time.sleep(1.2)
            r.clicar("Informar UF e CNPJ")
            f = r.foto("-2")
            ok("9e: leva à Loja com a orientação da guia",
               r.esperar(lambda: r.tem("Passo 1 de 2. Escolha o estado da loja.") and r.tem_igual("CNPJ da loja")), f)
            ok("9e: uma tela por cima do Início (sem ciclo)", r.pilha() == inicio + 1, f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("9e: desistir (Esc) volta ao Início", r.esperar(lambda: r.pilha() == inicio), f)
            ok("9e: desistir apaga a frase e a luz da guia", r.esperar(lambda: _guia_encerrada(r)), f)
            ok("9e: nada gravado", cnpj() == "")
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def comissao_paga(pasta):
    por_fora(pasta, f"""
        INSERT INTO conta_pagar (id, categoria_id, descricao, valor, vencimento, criado_em, dispositivo, competencia)
          VALUES ('cp-nav10b', 'cat-comissoes', 'Comissão de Ana · teste', 1000, date('now'), {AGORA}, {DISPOSITIVO},
                  strftime('%Y-%m', 'now'));
        INSERT INTO pagamento (id, conta_pagar_id, data, valor, forma, criado_em, dispositivo)
          VALUES ('pg-nav10b', 'cp-nav10b', date('now'), 1000, 'dinheiro', {AGORA}, {DISPOSITIVO});
        INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, conta_pagar_id,
                                         criado_em, dispositivo)
          SELECT 'cf-nav10b', id, date('now', 'start of month'), date('now'), 1, 10000, 1000, 'cp-nav10b',
                 {AGORA}, {DISPOSITIVO} FROM usuario WHERE nome = 'Ana';""")


def caso10c(placar, fotos):
    """Financeiro restrito. Consultar e gravar exigem autorizações distintas com o caixa conectado."""
    for operacao in ("fechar", "estornar"):
        with tempfile.TemporaryDirectory(prefix="rustinho-loja-nav10c-") as pasta:
            conferir_comissao_restrita(placar, fotos, pasta, operacao)


def conferir_comissao_restrita(placar, fotos, pasta, operacao):
    montar_loja(pasta)
    bia = ler(pasta, "SELECT id FROM usuario WHERE nome='Bia'")[0][0]
    if operacao == "fechar":
        # Venda sem devolução. A taxa do item é a combinada na venda.
        por_fora(pasta, """
            UPDATE venda SET criado_em=strftime('%Y-%m-%dT%H:%M:%SZ','now','-1 day')
             WHERE id=(SELECT id FROM venda WHERE situacao='concluida' AND tipo='venda'
                       AND vendedor_id=(SELECT id FROM usuario WHERE nome='Ana')
                       AND NOT EXISTS (SELECT 1 FROM devolucao WHERE venda_id=venda.id) ORDER BY rowid LIMIT 1);
            UPDATE venda_item SET comissao=1000 WHERE venda_id IN
                (SELECT id FROM venda WHERE date(criado_em,'localtime')=date('now','localtime','-1 day'));
        """)
    else:
        comissao_paga(pasta)

    r = placar.abrir(pasta, "TelaFinanceiro", {"secao":"comissoes"}, fotos, "10c-" + operacao)
    try:
        def clicar(texto):
            if not r.esperar(lambda: r.tem_igual(texto)) or not r.clicar(texto):
                raise RuntimeError("Faltou " + texto)
        def autorizar(acao, sem_efeito=None):
            if not r.esperar(lambda: r.tem_igual("Liberar")):
                raise RuntimeError("Faltou autorização para " + acao)
            if sem_efeito:
                r.digitar("incorreta")
                clicar("Liberar")
                if not r.esperar(lambda: r.tem("Senha do gerente errada")):
                    raise RuntimeError("Faltou recusa para " + acao)
                if not placar.ok("10c: senha recusada preserva os dados ao " + acao, sem_efeito(), r.foto("-recusa-" + acao)):
                    raise RuntimeError("Alteração antes da autorização")
            r.digitar(SENHA["Ana"])
            clicar("Liberar")
            if not r.esperar(lambda: not r.tem_igual("Liberar")):
                raise RuntimeError("Autorização recusada ao " + acao)

        r.entrar("Bia")
        autorizar("consultar o Financeiro")
        if operacao == "fechar":
            clicar("Ver até ontem")
        botao = "Fechar" if operacao == "fechar" else "Ver no A pagar"
        placar.ok("10c: antes de liberar equipe não vê ação da comissão alheia",
                  not r.tem_igual(botao) and not r.tem_igual("Ana"), r.foto("-propria"))
        clicar("Ver outras comissões")
        autorizar("consultar a equipe")
        if not r.esperar(lambda: r.rolar_ate(botao)):
            raise RuntimeError("Faltou " + botao + " da equipe")
        clicar(botao)
        if operacao == "fechar":
            def fechamentos():
                return ler(pasta, """SELECT f.criado_por, f.valor, c.valor, f.cancelado_em IS NOT NULL,
                                    c.cancelado_em IS NOT NULL, c.cancelado_por FROM comissao_fechamento f
                                    JOIN conta_pagar c ON c.id=f.conta_pagar_id
                                    JOIN usuario u ON u.id=f.usuario_id WHERE u.nome='Ana'""")
            def registros():
                # Verificar cada lado também sem vínculo, para detectar lançamentos incompletos.
                return (ler(pasta, "SELECT * FROM comissao_fechamento ORDER BY id"),
                        ler(pasta, "SELECT * FROM conta_pagar ORDER BY id"))
            antes_de_fechar = registros()
            clicar("Fechar e lançar")
            autorizar("fechar", lambda: registros() == antes_de_fechar)
            if not r.esperar(lambda: bool(fechamentos())):
                raise RuntimeError("Faltou o lançamento")
            antes = fechamentos()
            valor = antes[0][1]
            depois_de_fechar = registros()
            placar.ok("10c: foi acrescentado só um registro em cada tabela",
                      all(len(depois) == len(inicial) + 1 for inicial, depois in zip(antes_de_fechar, depois_de_fechar)))
            placar.ok("10c: fechamento único pelo caixa, com conta de mesmo valor",
                      valor > 0 and antes == [(bia, valor, valor, 0, 0, None)], r.foto("-fechou"))
            clicar("Desfazer")
            if not r.esperar(lambda: r.tem("Desfazer o fechamento?")):
                raise RuntimeError("Faltou confirmação para desfazer")
            confirmar(r, "Desfazer")
            autorizar("desfazer", lambda: registros() == depois_de_fechar)
            placar.ok("10c: caixa desfez o fechamento e a conta juntos",
                      r.esperar(lambda: fechamentos() == [(bia, valor, valor, 1, 1, bia)]), r.foto("-desfez"))
        else:
            def pagamentos():
                return ler(pasta, """SELECT p.estornado_por, p.valor, f.cancelado_em, c.cancelado_em
                                    FROM pagamento p JOIN conta_pagar c ON c.id=p.conta_pagar_id
                                    JOIN comissao_fechamento f ON f.conta_pagar_id=c.id WHERE p.id='pg-nav10b'""")
            clicar("Estornar")
            if not r.esperar(lambda: r.tem("Estornar o pagamento?")):
                raise RuntimeError("Faltou o motivo do estorno")
            r.digitar("conferencia")
            confirmar(r, "Estornar")
            autorizar("estornar", lambda: pagamentos()==[(None, 1000, None, None)])
            placar.ok("10c: caixa estornou só o pagamento e manteve conta e fechamento",
                      r.esperar(lambda: pagamentos()==[(bia, 1000, None, None)]), r.foto("-estornou"))
    except Exception:
        r.foto("-falha")
        raise
    finally:
        r.fechar()


def caso10b(placar, fotos):
    """Comissões: o fechamento já pago oferece "Ver no A pagar" (Opções); abre a ficha da conta; ao fechar, volta a
    Comissões. Nada muda de valor (o pagamento não é estornado, o fechamento não é desfeito)."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav10b-")
    try:
        montar_loja(pasta)
        comissao_paga(pasta)
        # Deixar o fechamento dentro da consulta até ontem, mesmo no primeiro dia do mês.
        por_fora(pasta, """UPDATE comissao_fechamento SET de=date('now','localtime','-2 days'),
                       ate=date('now','localtime','-1 day') WHERE id='cf-nav10b'""")
        intacto = lambda: ler(pasta, "SELECT (SELECT estornado_em FROM pagamento WHERE id = 'pg-nav10b'), "  # noqa: E731
                                     "(SELECT cancelado_em FROM comissao_fechamento WHERE id = 'cf-nav10b'), "
                                     "(SELECT valor FROM conta_pagar WHERE id = 'cp-nav10b')") == [(None, None, 1000)]
        r = placar.abrir(pasta, "TelaFinanceiro", {"secao": "comissoes"}, fotos, "10b-gerente")
        try:
            r.entrar("Ana")
            inicio, fim, de, ate = ler(pasta, """SELECT strftime('%d/%m/%Y','now','localtime','start of month'),
                    strftime('%d/%m/%Y','now','localtime'), strftime('%d/%m/%Y','now','localtime','start of month','-3 days'),
                    strftime('%d/%m/%Y','now','localtime','-1 day')""")[0]
            for atual, novo in ((inicio, de), (fim, ate)):
                if not r.esperar(lambda: r.tem_igual(atual)) or not r.clicar(atual):
                    raise RuntimeError("Não apareceu a data " + atual)
                xdo("key", "ctrl+a")
                r.digitar(novo)
            confirmar(r, "Ver")
            ok("10b: período personalizado", r.esperar(lambda: r.tem_igual(de) and r.tem_igual(ate)))
            f = r.foto("-1")
            ok("10b: o fechamento pago oferece Ver no A pagar (e não Desfazer)",
               r.esperar(lambda: r.rolar_ate("Ver no A pagar")) and not r.tem_igual("Desfazer"), f)
            base_pilha = r.pilha()
            r.clicar("Ver no A pagar")
            f = r.foto("-2")
            ok("10b: abre a ficha da conta da comissão", r.esperar(lambda: r.tem("Comissão de Ana · teste")), f)
            ok("10b: na mesma tela (sem empilhar)", r.pilha() == base_pilha, f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("10b: fechar a ficha volta a Comissões", r.esperar(lambda: r.tem_igual("Ver no A pagar")), f)
            time.sleep(1.0)
            r.foto("-d")  # a volta, com o fechamento destacado (conferência visual)
            ok("10b: o início e o fim personalizados foram preservados", r.tem_igual(de) and r.tem_igual(ate))
            ok("10b: nada mudou de valor", intacto())
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def caso_destaque(placar, fotos):
    """9a, 9c e 10a: com o registro exato (alvo), a parte abre com a linha à vista e destacada (as fotos "-d"
    mostram o véu e a luz em volta da linha; o roteiro não enxerga o destaque, a foto sim); nada é gravado."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-navdest-")
    try:
        montar_loja(pasta, avisos=True)
        por_fora(pasta, "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando) "
                        "SELECT 'produto', json_array(id), 'v1', 'v2', 'caixa-2', datetime('now') FROM produto "
                        "ORDER BY criado_em LIMIT 1")
        conflito = ler(pasta, "SELECT MAX(id) FROM sync_conflito")[0][0]
        encomenda = ler(pasta, "SELECT id FROM encomenda WHERE situacao = 'aberta' LIMIT 1")[0][0]
        antes = ler(pasta, "SELECT (SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL), "
                           "(SELECT COUNT(*) FROM encomenda WHERE situacao = 'aberta')")
        r = placar.abrir(pasta, "TelaDuplicatas", {"alvo": f"conflito:{conflito}"}, fotos, "destaque-9a")
        try:
            r.entrar("Ana")
            ok("9a: Duplicatas abre com o conflito à vista", r.esperar(lambda: r.tem_igual("Ver no histórico")), r.foto("-1"))
            time.sleep(1.5)
            r.foto("-d")
        finally:
            r.fechar()
        r = placar.abrir(pasta, "TelaEstoque", {"secao": "encomendas", "alvo": f"encomenda:{encomenda}"}, fotos,
                         "destaque-10a")
        try:
            r.entrar("Ana")
            ok("10a: Encomendas abre com a encomenda à vista", r.esperar(lambda: r.tem("Pastilha dianteira")), r.foto("-1"))
            time.sleep(1.5)
            r.foto("-d")
        finally:
            r.fechar()
        ok("9a/10a: nada resolvido nem gravado", ler(pasta, "SELECT (SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em "
                                                           "IS NULL), (SELECT COUNT(*) FROM encomenda WHERE situacao = "
                                                           "'aberta')") == antes)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def caso10a(placar, fotos):
    """10a pelo Início: "Ver encomendas" (uma encomenda só) leva à linha dela em Estoque › Encomendas; o Esc
    (cancelar) volta ao Início sem empilhar nada e sem mudar a encomenda."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav10a-")
    try:
        montar_loja(pasta, avisos=True)
        situacao = lambda: ler(pasta, "SELECT id, situacao FROM encomenda ORDER BY id")  # noqa: E731
        antes = situacao()
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "10a-gerente")
        try:
            r.entrar("Ana")
            inicio = r.pilha()
            pilula = r.trazer_pilula("encomenda para pedir")
            ok("10a: a notificação oferece Ver encomendas", pilula is not None and pilula["botao"] is not None
               and pilula["botao"][2] == "Ver encomendas", f"{r.foto('-1')} {pilula}")
            r.clicar_na_pilula("encomenda para pedir")
            f = r.foto("-2")
            ok("10a: leva a Estoque › Encomendas com a encomenda à vista",
               r.esperar(lambda: r.tem("Pastilha dianteira") and r.pilha() == inicio + 1), f)
            ok("10a: com as ações dela à vista (a linha escolhida)", r.tem_igual("Cancelar encomenda"), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("10a: cancelar (Esc) volta ao Início, sem empilhar", r.esperar(lambda: r.pilha() == inicio), f)
            ok("10a: a encomenda não mudou", situacao() == antes)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def caso10a_repetido(placar, fotos):
    """I1 (decisão do proprietário, 15/11/2026; 0915-M): o mesmo número de encomenda em dois caixas. O Início avisa
    ("Duas encomendas têm o número N"), e "Ver encomendas" leva à encomenda do OUTRO caixa, à vista e com as ações
    dela; o Esc volta ao Início sem empilhar; nenhuma encomenda muda."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav10a2-")
    try:
        montar_loja(pasta, avisos=True)
        # Como a troca de dados traria: a encomenda do Caixa 2, com o mesmo número de uma deste caixa.
        por_fora(pasta, "CREATE TEMP TABLE outra AS SELECT * FROM encomenda WHERE situacao = 'aberta' LIMIT 1; "
                        "UPDATE outra SET id = 'enc-caixa-2', dispositivo = 'caixa-2', cliente_nome = 'Cliente do Caixa 2', "
                        "descricao = 'Correia dentada'; INSERT INTO encomenda SELECT * FROM outra;")
        situacao = lambda: ler(pasta, "SELECT id, situacao FROM encomenda ORDER BY id")  # noqa: E731
        antes = situacao()
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, "10a2-gerente")
        try:
            r.entrar("Ana")
            inicio = r.pilha()
            numero = ler(pasta, "SELECT numero FROM encomenda WHERE id = 'enc-caixa-2'")[0][0]
            aviso = f"Duas encomendas têm o número {numero}. Confira de quem é cada uma."
            pilula = r.trazer_pilula(aviso)
            ok("10a (I1): o Início avisa o número repetido em caixas diferentes", pilula is not None
               and pilula["frase"] == aviso, f"{r.foto('-1')} {pilula}")
            r.clicar_na_pilula(aviso)
            f = r.foto("-2")
            ok("10a (I1): leva a Estoque › Encomendas com a encomenda do outro caixa à vista",
               r.esperar(lambda: r.tem("Correia dentada") and r.pilha() == inicio + 1), f)
            ok("10a (I1): com as ações dela à vista (a linha escolhida)", r.tem_igual("Cancelar encomenda"), f)
            xdo("key", "Escape")
            f = r.foto("-3")
            ok("10a (I1): cancelar (Esc) volta ao Início, sem empilhar", r.esperar(lambda: r.pilha() == inicio), f)
            ok("10a (I1): nenhuma encomenda mudou", situacao() == antes)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def desativar(pasta, nome):
    """Como a troca de dados faria ao receber de outro caixa: o usuário fica inativo (o mesmo de
    telas_estab_sessao.py)."""
    # Ao ser importado, telas_estab_sessao troca base.TELA pela tela virtual dele (:65): sem devolver a nossa, as
    # teclas e os próximos Rustinhos iriam para uma tela que não existe (foi o que derrubou o 7i e os casos seguintes).
    tela = base.TELA
    import telas_estab_sessao
    base.TELA = tela
    telas_estab_sessao.desativar(pasta, nome)


def caso7i(placar, fotos):
    """Caso 7 com interrupção: um caixa (Bia) é recusado pelo registro inconsistente, pede "Ver o registro" (a guia
    pede a senha do gerente) e, no meio, é desativado em outro caixa. Ao tentar concluir, a sessão acaba: volta à
    entrada, **nada é recebido**, nenhuma janelinha nem faixa da guia sobra por cima, e a próxima pessoa entra
    normalmente. (A sessão encerrada descarta a tela de origem por segurança, de propósito: não é perda da
    navegação; a recuperação do trabalho é da 0.9.19.)"""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav7i-")
    try:
        montar_loja(pasta)
        por_fora(pasta, """
            INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, aberto_por, valor_inicial)
              SELECT 'sessao-nav7i', valor, 'Caixa 1', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                     (SELECT id FROM usuario WHERE nome = 'Ana'), 0
                FROM config WHERE chave = 'dispositivo_id';
            INSERT INTO conta_receber (id, cliente_id, descricao, valor, vencimento, criado_em, dispositivo)
              SELECT 'cr-nav7i', id, 'Caderno', 5000, date('now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                     (SELECT valor FROM config WHERE chave = 'dispositivo_id')
                FROM pessoa WHERE nome = 'Zé da Oficina';
            INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
              VALUES ('conta_receber', '["cr-nav7i"]', 'pessoa', '["sumiu"]', 'inconsistente',
                      '2026-01-01T00:00:00Z', 'log');""")
        ze = ler(pasta, "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'")[0][0]
        ja_havia = ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0]
        r = placar.abrir(pasta, "TelaReceber", {"clienteInicial": ze}, fotos, "7i-caixa")
        try:
            r.entrar("Bia")
            r.esperar(lambda: r.tem("Receber tudo"))
            r.clicar("Receber tudo")
            r.esperar(lambda: r.tem("Receber de"))
            time.sleep(0.6)
            confirmar(r, "Receber")
            ok("7i: a recusa oferece Ver o registro ao caixa", r.esperar(lambda: r.tem_igual("Ver o registro")), r.foto("-1"))
            r.clicar("Ver o registro")
            ok("7i: a guia pede a senha do gerente ao caixa", r.esperar(lambda: r.tem(PEDIDO) or r.tem("Liberar")), r.foto("-2"))
            desativar(pasta, "Bia")
            xdo("key", "Escape")  # desiste da senha: volta ao Receber, com a janelinha reaberta
            desde_esc = time.time()
            # Lacuna 14 (18/11/2026): o programa pode notar a sessão encerrada já ao desistir (volta direto à
            # entrada) ou só ao tentar concluir (volta ao Receber com a janelinha). Os dois caminhos são seguros;
            # o que o caso exige vem depois: entrada, nada recebido, nada da guia por cima.
            # A mesma leitura decide o caminho (INT9-R3: uma leitura a menos numa CI lenta).
            tx, decorrido = _ler_ate(r, lambda tx: _tem(tx, "Receber de") or _tem(tx, "Quem está usando?"), desde_esc, 8)
            ok("7i: desistir da senha volta ao Receber (com a janelinha) ou, com a sessão já encerrada, à entrada",
               tx is not None, r.foto("-2b"))
            alternativo = tx is not None and not _tem(tx, "Quem está usando?")
            if alternativo:
                time.sleep(0.6)
                confirmar(r, "Receber")  # tenta concluir: a sessão já acabou
                tx, decorrido = _ler_ate(r, lambda tx: _tem(tx, "Quem está usando?"), desde_esc)
            seguinte = _mais_uma_leitura(r, desde_esc) if tx is not None else (None, None)
            f = r.foto("-3")
            ok("7i: a sessão encerrada volta à tela de entrada", tx is not None and _tem(tx, "Quem está usando?"), f)
            print(f"MEDIDA 7i: caminho {'Receber primeiro' if alternativo else 'direto à entrada'}; "
                  f"entrada lida {decorrido:.1f} s depois do Esc", flush=True)
            # T043-R2 e INT9-R3: nos DOIS caminhos, a faixa (9 s) pode estar à vista; a entrada é conferida na leitura
            # que a mostrou, e essa leitura tem de vir antes de 8 s do Esc.
            _entrada_sem_sobras(ok, "7i", tx if tx is not None and _tem(tx, "Quem está usando?") else None,
                                decorrido, f, seguinte)
            ok("7i: nada foi recebido", ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0] == ja_havia)
            r.entrar("Ana")
            f = r.foto("-4")
            # Depois de entrar, o programa abre de novo a tela de partida do roteiro (Vender / Receber), onde o nome da
            # pessoa não aparece: a prova é a entrada ter saído e nada da guia ter sobrado.
            ok("7i: a próxima pessoa entra normalmente, sem resto da guia",
               r.esperar(lambda: not r.tem("Quem está usando?") and r.pilha() is not None)
               and not r.tem("Registro inconsistente") and not r.tem("conclua a operação"), f)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def _loja_7j(pasta, sufixo):
    """A loja do 7j/7k: caixa aberto, uma conta do Zé de registro inconsistente."""
    montar_loja(pasta)
    por_fora(pasta, f"""
        INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, aberto_por, valor_inicial)
          SELECT 'sessao-nav{sufixo}', valor, 'Caixa 1', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                 (SELECT id FROM usuario WHERE nome = 'Ana'), 0
            FROM config WHERE chave = 'dispositivo_id';
        INSERT INTO conta_receber (id, cliente_id, descricao, valor, vencimento, criado_em, dispositivo)
          SELECT 'cr-nav{sufixo}', id, 'Caderno', 5000, date('now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                 (SELECT valor FROM config WHERE chave = 'dispositivo_id')
            FROM pessoa WHERE nome = 'Zé da Oficina';
        INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
          VALUES ('conta_receber', '["cr-nav{sufixo}"]', 'pessoa', '["sumiu"]', 'inconsistente',
                  '2026-01-01T00:00:00Z', 'log');""")
    return ler(pasta, "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'")[0][0]



# INT9-R3 (revisão da integ9, 18/11/2026): o que não pode sobrar na tela de entrada nos casos 7i, 7j e 7k.
SOBRAS_DA_GUIA = (TITULO_7, "Pronto. Pode continuar.", "ficou inconsistente", "Receber de", "Registro inconsistente", "conclua a operação", "ainda não foi concluída")


def _tem(tx, pedaco):
    return any(simples(pedaco) in simples(t) for _, _, t in tx)


def _ler_ate(r, condicao, desde, segundos=15):
    """Lê a tela até uma leitura satisfazer `condicao(leitura)`. Devolve (a leitura, os segundos desde `desde` até o
    fim dela) ou (None, segundos). O tempo é tomado logo depois da leitura, antes de qualquer foto."""
    fim = time.time() + segundos
    while time.time() < fim:
        try:
            tx = r.textos()
        except RuntimeError:
            tx = []
        if condicao(tx):
            return tx, time.time() - desde
        time.sleep(0.2)
    return None, time.time() - desde


def _mais_uma_leitura(r, desde):
    """INT9-R10: a leitura logo seguinte à que mostrou a entrada (antes da foto), com os segundos desde `desde`."""
    try:
        tx = r.textos()
    except RuntimeError:
        tx = None
    return tx, time.time() - desde


def _entrada_sem_sobras(ok, rotulo, tx, decorrido, f, seguinte=(None, None)):
    """INT9-R3: a entrada e as sobras são conferidas NA MESMA leitura, e essa leitura tem de ter vindo antes de 8 s
    (a faixa temporária podia sumir sozinha em 9 s; numa CI lenta, de 2,5 a 3,5 s por leitura, leituras
    separadas depois da foto podiam chegar quando ela já tinha sumido).
    INT9-R10: a faixa da mutação B vem por um `Qt.callLater` DEPOIS da troca para a entrada; uma leitura que caísse
    entre os dois veria a entrada limpa. Por isso a leitura SEGUINTE (`seguinte` = (leitura, segundos)) também é
    conferida, se ainda veio antes de 8 s; se veio depois, fica anotada e não conta (a faixa pode ter sumido)."""
    sobras = [s for s in SOBRAS_DA_GUIA if tx and _tem(tx, s)]
    tx2, dec2 = seguinte
    vale2 = tx2 is not None and dec2 is not None and dec2 < 8
    sobras2 = [s for s in SOBRAS_DA_GUIA if vale2 and _tem(tx2, s)]
    print(f"MEDIDA {rotulo}: entrada lida {decorrido:.1f} s depois do início da faixa; sobras na mesma leitura: "
          f"{sobras or 'nenhuma'}; leitura seguinte "
          + (f"{dec2:.1f} s, sobras: {sobras2 or 'nenhuma'}" if vale2 else
             f"{'sem leitura' if dec2 is None else f'{dec2:.1f} s, depois de 8 s: não conta'}"), flush=True)
    ok(f"{rotulo}: a entrada foi lida antes de a faixa poder sumir sozinha ({decorrido:.1f} s de 9)",
       tx is not None and decorrido < 8, f)
    ok(f"{rotulo}: nenhuma janelinha do recebimento nem faixa da guia na tela de entrada (na leitura que a mostrou "
       "e na seguinte, se antes de 8 s)",
       tx is not None and not sobras and not sobras2, f"{f} sobras: {sobras} / na seguinte: {sobras2}")


def _desistir_com_faixa(r, rotulo):
    """Cancela a consulta com a guia ativa. A janelinha volta com o motivo da recusa, sem aviso de desistência."""
    r.esperar(lambda: r.tem("Receber tudo"))
    r.clicar("Receber tudo")
    r.esperar(lambda: r.tem("Receber de"))
    time.sleep(0.6)
    confirmar(r, "Receber")
    r.esperar(lambda: r.tem_igual("Ver o registro"))
    r.clicar("Ver o registro")
    if not r.esperar(lambda: r.tem(PEDIDO) and r.tem(TITULO_7)):
        raise AssertionError(f"{rotulo}: faltou a guia com o pedido de senha")
    xdo("key", "Escape")
    inicio = time.time()
    voltou = r.esperar(lambda: r.tem("Receber de") and r.tem("ficou inconsistente") and _guia_encerrada(r))
    return inicio, voltou


def caso7j(placar, fotos):
    """O caixa desiste da senha antes de ser desativado. A pergunta, a recusa e a guia não podem ir para a
    entrada ao tentar concluir (BUG-20261118-SJ7F)."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav7j-")
    try:
        ze = _loja_7j(pasta, "7j")
        ja_havia = ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0]
        r = placar.abrir(pasta, "TelaReceber", {"clienteInicial": ze}, fotos, "7j-caixa")
        try:
            r.entrar("Bia")
            inicio, viu = _desistir_com_faixa(r, "7j")
            ok("7j: desistir reabre o recebimento com o motivo da recusa e apaga a guia", viu, r.foto("-1"))
            desativar(pasta, "Bia")
            time.sleep(0.6)
            confirmar(r, "Receber")  # tenta concluir: a sessão cai
            # R4 da revisão do condutor e INT9-R3: o tempo e as sobras na mesma leitura que mostrou a entrada.
            tx, decorrido = _ler_ate(r, lambda tx: _tem(tx, "Quem está usando?"), inicio)
            seguinte = _mais_uma_leitura(r, inicio) if tx is not None else (None, None)
            f = r.foto("-2")
            ok("7j: a sessão encerrada volta à tela de entrada", tx is not None, f)
            _entrada_sem_sobras(ok, "7j", tx, decorrido, f, seguinte)
            ok("7j: o foco já está na senha na primeira leitura da entrada", tx and any(
                (x, y, "TESTE_ROTULO_COM_FOCO") in tx for x, y, texto in tx if texto.startswith("Senha de ")), f)
            ok("7j: a entrada explica a desativação sem aviso de busca", all(
                leitura and _tem(leitura, "Seu usuário foi desativado") and not _tem(leitura, "Não deu para limpar a busca")
                for leitura in (tx, seguinte[0])), f)
            ok("7j: nada foi recebido", ler(pasta, "SELECT COUNT(*) FROM recebimento")[0][0] == ja_havia)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def caso7k(placar, fotos):
    """BUG-20261118-SJ7F, achado 1 da revisão do condutor: a mesma faixa por outra troca da pilha inteira. O caixa
    desiste da senha do gerente, volta ao Receber com a faixa "ainda não foi concluída" (9 s), fecha a janelinha, volta
    ao Início e toca em "Trocar usuário" antes de a faixa sumir: a faixa NÃO vai junto para a tela de entrada.

    Desde a T084 (texto O) o "Trocar usuário" abria a tela de Usuários, e o R1 (D-AUD-3, decisão de 25/11/2026) o
    tirou do Início: sair da conta é o "Sair" da tela de Usuários, que pede a senha do gerente à caixa. O caminho deste
    caso (a caixa desiste da senha do gerente e sai da conta antes de a faixa sumir) não existe mais como era."""
    placar.nao_se_aplica("7k", "R1 (25/11/2026): o Trocar usuário saiu do Início e o Sair fica em Usuários, atrás da "
                         "senha do gerente para a caixa; a faixa na troca da pilha inteira segue provada pelo 7j, e o "
                         "Sair pelo telas_r1_sair")
    return
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-nav7k-")
    try:
        ze = _loja_7j(pasta, "7k")
        r = placar.abrir(pasta, "TelaReceber", {"clienteInicial": ze}, fotos, "7k-caixa")
        try:
            r.entrar("Bia")
            inicio, viu = _desistir_com_faixa(r, "7k")
            ok("7k: desistir volta ao Receber com a janelinha e a faixa \"ainda não foi concluída\"", viu, r.foto("-1"))
            # Esc até o Início: fecha a janelinha e volta (no celular, com o cliente aberto, há um nível a mais: a
            # janelinha, o cliente, a lista "Quem deve"; no computador, dois).
            for _ in range(4):
                xdo("key", "Escape")
                time.sleep(0.5)
                if r.tem("Trocar usuário"):
                    break
            ok("7k: no Início, com a faixa ainda à vista",
               r.esperar(lambda: r.tem("Trocar usuário") and r.tem("ainda não foi concluída"), 5), r.foto("-2"))
            r.clicar("Trocar usuário")
            # INT9-R3: o tempo e as sobras na mesma leitura que mostrou a entrada.
            tx, decorrido = _ler_ate(r, lambda tx: _tem(tx, "Quem está usando?"), inicio, 10)
            seguinte = _mais_uma_leitura(r, inicio) if tx is not None else (None, None)
            f = r.foto("-3")
            ok("7k: trocar de usuário vai para a tela de entrada", tx is not None, f)
            _entrada_sem_sobras(ok, "7k", tx, decorrido, f, seguinte)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


CASOS = {"8": caso8, "5": caso5, "4": caso4, "6": caso6, "7": caso7, "7i": caso7i, "7j": caso7j, "7k": caso7k,
         "9": caso9, "9b": caso9b, "9e": caso9e, "10a": caso10a, "10a2": caso10a_repetido, "10b": caso10b, "10c": caso10c,
         "destaque": caso_destaque}


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    # Só telas virtuais conhecidas (0.9.18: também :91 a :93, as das frentes
    # do visual, e :60 a :74, as reservadas às frentes de trabalho); nunca a
    # área de trabalho de verdade.
    aceitas = [":76", ":77", ":88", ":89", ":91", ":92", ":93"] + [f":{n}" for n in range(60, 75)]
    if TELA not in aceitas:
        sys.exit(f"use RUSTINHO_TELA=:76, :77, :88, :89, :91 a :93 ou :60 a :74 (pedida: {TELA})")
    args = [a for a in sys.argv[1:]]
    escolhidos = list(CASOS)
    if "--casos" in args:
        i = args.index("--casos")
        escolhidos = args[i + 1].split(",")
        del args[i:i + 2]
    fotos = args[0] if args else tempfile.mkdtemp(prefix="rustinho-fotos-navcasos-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    if xvfb.poll() is not None:
        sys.exit(f"a tela virtual {TELA} não abriu")
    placar = Placar()
    try:
        for c in escolhidos:
            print(f"--- caso {c}", flush=True)
            try:
                CASOS[c](placar, fotos)
            except Exception as e:  # o caso parou no meio: conta como falha
                placar.ok(f"caso {c} chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    pulados = f", não se aplicam: {len(placar.nao_se_aplicam)} ({', '.join(placar.nao_se_aplicam)})" \
        if placar.nao_se_aplicam else ""
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados{pulados}")
    print("TUDO CERTO" if placar.errados == 0 else "HOUVE FALHAS")
    print("fotos em", fotos)
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
