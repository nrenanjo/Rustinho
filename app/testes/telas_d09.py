#!/usr/bin/env python3
"""Teste automático das telas da D-09 (o caixa e os custos).

Abre o Rustinho de verdade numa tela virtual (Xvfb), entra como caixa e como
gerente e confere o que cada um vê: o Rustinho, aberto com
`--textos-da-tela`, escreve cada texto da tela e onde ele está quando recebe
Ctrl+Shift+F12. No fim, o caixa muda o preço de uma peça com custo: a tela
tem de pedir a senha do gerente e, com ela, salvar uma vez só.

Precisa de: Xvfb, xdotool, ImageMagick (import, para as fotos) e o Rustinho
compilado (cargo build -p rustinho). Usa uma loja de teste numa pasta
temporária (a mesma dos testes de estabilidade); a loja de verdade não é
tocada.

    python3 app/testes/telas_d09.py [pasta para as fotos]

Sai com 0 se tudo conferiu; senão diz o que faltou e onde está a foto.
"""

import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import unicodedata

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _aux_nucleo  # noqa: E402
import tela_virtual  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PROGRAMA = os.environ.get("RUSTINHO_PROGRAMA", os.path.join(RAIZ, "target", "debug", "rustinho"))
# A tela virtual pode ser trocada (RUSTINHO_TELA=:88) quando a de sempre
# estiver ocupada por um Xvfb que ficou aberto.
TELA = os.environ.get("RUSTINHO_TELA", ":79")


def ambiente_neutro():
    """O mesmo ambiente em qualquer computador (T-12), para todos os testes
    das telas, que importam este arquivo.

    - Só X11: numa sessão Wayland o Qt abriria a janela na área de trabalho
      de verdade, e o teste ficaria esperando a tela de entrada.
    - As mensagens do Qt na saída de erro: com journald, o Qt do sistema as
      manda para o journal quando a saída não é um terminal, e os textos da
      tela se perderiam.
    - Sem o tema do desktop (KDE, GNOME...): a janela de arquivos é a do
      próprio Qt, que os testes sabem usar, e nenhuma janela do sistema abre
      na área de trabalho."""
    os.environ.pop("WAYLAND_DISPLAY", None)
    os.environ["QT_QPA_PLATFORM"] = "xcb"
    os.environ["QT_FORCE_STDERR_LOGGING"] = "1"
    for v in ("XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION", "KDE_FULL_SESSION",
              "KDE_SESSION_VERSION", "KDE_SESSION_UID", "GNOME_DESKTOP_SESSION_ID",
              "QT_QPA_PLATFORMTHEME", "QT_STYLE_OVERRIDE", "APPIMAGE"):
        os.environ.pop(v, None)


ambiente_neutro()
SENHA = {"Ana": "12345678", "Bia": "1111"}


def interfaces_fora_do_isolamento(linhas=None):
    """As interfaces de rede além da `lo` e das de tipo `dummy` (a `d0` do executor confinado e a `dummy0` da suíte do
    núcleo: não saem do computador). Pergunta ao `ip`, que mostra a rede do próprio processo (o /sys/class/net mostra a
    rede de quem montou o /sys, e dentro do `unshare -rn` ainda listaria as interfaces do computador). `linhas`
    (a saída do `ip -o -d link show`) serve à prova do próprio teste."""
    if linhas is None:
        try:
            linhas = subprocess.run(["ip", "-o", "-d", "link", "show"], capture_output=True, text=True,
                                    timeout=10, check=True).stdout.splitlines()
        except (OSError, subprocess.SubprocessError):
            return ["(a lista de interfaces não abriu)"]
    fora = []
    for ln in linhas:
        partes = ln.split()
        if len(partes) < 2:
            continue
        nome = partes[1].rstrip(":").split("@")[0]
        if nome != "lo" and " dummy " not in f" {ln} ":
            fora.append(nome)
    return sorted(fora)


def exigir_isolamento(tela):
    """T023 (parecer 115, B-1): os roteiros da Beta abrem a loja na porta fixa (47810). Fora da rede isolada (o executor
    confinado, o rodar_isolado.sh ou o `unshare -rn` da bateria), eles ocupariam a porta do Rustinho de verdade e
    conversariam com a rede. Sem isolamento, ou com a tela virtual já ocupada, o roteiro não roda: sai com 2
    (INCONCLUSIVO), nunca com aprovação. Na CI (CI=true, a máquina descartável do GitHub, sem Rustinho de verdade), a
    rede não é exigida."""
    problemas = []
    if os.environ.get("CI") != "true":
        fora = interfaces_fora_do_isolamento()
        if fora:
            problemas.append(f"a rede não está isolada (interfaces além da lo: {', '.join(fora)})")
    numero = tela.lstrip(":")
    ocupada = [c for c in (f"/tmp/.X11-unix/X{numero}", f"/tmp/.X{numero}-lock") if os.path.exists(c)]
    if ocupada:
        problemas.append(f"a tela virtual {tela} já está ocupada ({', '.join(ocupada)})")
    if problemas:
        print("INCONCLUSIVO: " + "; ".join(problemas) + ". Rode pelo executor confinado ou pelo rodar_isolado.sh.",
              flush=True)
        sys.exit(2)


def ambiente_do_programa(pid, programa=None, prazo=5.0):
    """O ambiente do Rustinho do teste (`/proc/<pid>/environ`), lido só depois de o
    processo já ser o programa (`/proc/<pid>/cmdline` começa por `programa`).

    BUG-20261124-JNAP (variante local, 24/11): logo depois do `Popen`, antes do
    `exec`, o `/proc/<pid>/environ` ainda é o do Python que criou o processo; com o
    `DISPLAY=:0` da sessão de quem roda a bateria, a conferência concluía na hora
    "não está na tela virtual" (mais vezes com a máquina carregada, quando essa
    janela entre o `fork` e o `exec` cresce). Logo depois do `exec` o arquivo também
    pode vir vazio (N05): lê de novo. Devolve o dicionário, ou None se o processo
    terminou ou não virou o programa no prazo."""
    programa = (programa or PROGRAMA).encode()
    fim = time.monotonic() + prazo
    while time.monotonic() < fim:
        try:
            with open(f"/proc/{pid}/cmdline", "rb") as f:
                eh_o_programa = f.read().split(b"\0")[0] == programa
            if eh_o_programa:
                with open(f"/proc/{pid}/environ", "rb") as f:
                    amb = dict(x.split(b"=", 1) for x in f.read().split(b"\0") if b"=" in x)
                if amb:
                    return amb
        except (FileNotFoundError, ProcessLookupError):
            return None
        except OSError:
            pass
        time.sleep(0.05)
    return None


def simples(t):
    """Sem acento, minúsculo e com um espaço só."""
    t = unicodedata.normalize("NFKD", t)
    t = "".join(c for c in t if not unicodedata.combining(c))
    return re.sub(r"\s+", " ", t).strip().lower()


def montar_loja(pasta):
    _aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    filtro = c.execute("SELECT id FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0]
    compra = c.execute("SELECT id FROM compra ORDER BY rowid LIMIT 1").fetchone()[0]
    oleo = c.execute("SELECT id FROM produto WHERE nome = 'Óleo 5W30'").fetchone()[0]
    c.close()
    return filtro, compra, oleo


def preco_gravado(pasta, peca):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    v = c.execute("SELECT preco FROM produto_preco WHERE produto_id = ? AND tabela = 1", (peca,)).fetchone()[0]
    c.close()
    return v


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


class Rustinho:
    def __init__(self, pasta, tela, props, fotos, nome):
        self.fotos = fotos
        self.nome = nome
        self.saida = os.path.join(fotos, nome + ".log")
        env = dict(os.environ, DISPLAY=TELA, QT_QUICK_BACKEND="software", RUSTINHO_DADOS=pasta,
                   QT_LOGGING_RULES="qml.info=true;js.info=true;default.info=true")
        self.log = open(self.saida, "w")
        # RUSTINHO_ARGS_TESTE: opções a mais, só de teste (ex.: --atraso-conferencia-lista=1000 no
        # telas_lista_que_muda.py). Sem a variável, nada muda.
        extras = os.environ.get("RUSTINHO_ARGS_TESTE", "").split()
        self.p = subprocess.Popen(
            [PROGRAMA, "--textos-da-tela", *extras, "--abrir", tela, "--props", json.dumps(props)],
            env=env, stdout=self.log, stderr=self.log,
        )

    def textos(self):
        """[(x, y, texto)] do que está na tela agora."""
        with open(self.saida) as f:
            antes = f.read().count("TEXTOS-DA-TELA-FIM")
        xdo("key", "ctrl+shift+F12")
        fim = time.monotonic() + 10.0
        passo = 0.06
        while time.monotonic() < fim:
            time.sleep(passo)
            with open(self.saida) as f:
                tudo = f.read()
            if tudo.count("TEXTOS-DA-TELA-FIM") > antes:
                bloco = tudo.split("TEXTOS-DA-TELA-INICIO")[-1].split("TEXTOS-DA-TELA-FIM")[0]
                lista = []
                for linha in bloco.splitlines():
                    p = linha.split("\t")
                    if len(p) == 3 and p[0].lstrip("-").isdigit() and p[1].lstrip("-").isdigit():
                        lista.append((int(p[0]), int(p[1]), p[2]))
                return lista
            if passo < 0.15:
                passo = min(0.15, passo * 1.4)
        raise RuntimeError(f"o Rustinho não escreveu os textos da tela (veja {self.saida})")

    def textos_para_clicar(self, limite=4.0):
        """Os textos da tela, lidos quando o clique vale. N6 e YVZ4 (decisões do proprietário de 18/11/2026): enquanto
        as telas descem ou voltam com o aviso ou a guia, e logo depois de uma operação gravada, o programa descarta o
        clique nas telas (o programa diz TESTE_CLIQUE_DESCARTADO:1 na leitura, só nos testes). O roteiro espera esse
        instante passar e só então lê onde clicar (as posições de durante o movimento também não valem). Um programa
        de antes da N6 não diz nada: lê uma vez só, como sempre."""
        fim = time.time() + limite
        while True:
            tx = self.textos()
            if not any(t == "TESTE_CLIQUE_DESCARTADO:1" for _, _, t in tx) or time.time() > fim:
                return tx
            time.sleep(0.15)

    def clicar(self, texto, comeca=False):
        for x, y, t in self.textos_para_clicar():
            if simples(t) == simples(texto) or (comeca and simples(t).startswith(simples(texto))):
                xdo("mousemove", str(x), str(y), "click", "1")
                return True
        return False

    def clicar_seta_de_cima(self):
        """Clica na seta de retorno de cima de tudo: a da janelinha aberta ou,
        sem janelinha, a da tela. Desde a correção definitiva do botão de
        retorno (0.9.18, 07/11/2026) todas as setas são só o desenho, com o
        mesmo nome acessível ("Voltar"); a da tela vem antes na lista dos
        textos e a da janelinha (por cima), depois."""
        setas = [(x, y) for x, y, t in self.textos_para_clicar() if t.startswith("GEO:setaDeRetorno:")]
        if not setas:
            return False
        xdo("mousemove", str(setas[-1][0]), str(setas[-1][1]), "click", "1")
        return True

    def posicao_do_texto(self, texto):
        """(x, y) do texto na tela agora, ou None."""
        for x, y, t in self.textos():
            if simples(t) == simples(texto):
                return x, y
        return None

    def entrar(self, usuario, senha=None):
        """Clica no nome na tela de entrada e digita a senha (`senha`, ou a de
        sempre deste usuário em `SENHA`: a de uma loja nova, que segue a DP-33).

        H20 × roteiros (integração 2, 13/11): desde a H20 (a entrada rola, com
        os cartões de dois em dois), a primeira leitura da tela de entrada pode
        pegar o layout ainda provisório (os cartões um sobre o outro, o nome
        64 px abaixo de onde fica); o clique ali cai fora do cartão e a tela
        continua na entrada. Antes de clicar, a posição do nome tem de ser a
        mesma em duas leituras seguidas."""
        anterior = None
        fim = time.monotonic() + 40.0
        while time.monotonic() < fim:
            time.sleep(0.20 if anterior is not None else 0.15)
            try:
                posicao = self.posicao_do_texto(usuario)
            except RuntimeError:
                posicao = None
            if posicao is not None and posicao == anterior:
                xdo("mousemove", str(posicao[0]), str(posicao[1]), "click", "1")
                break
            anterior = posicao
        else:
            raise RuntimeError(f"a tela de entrada não apareceu (veja {self.saida})")
        # Espera reativa até o campo de senha aparecer (mantém tolerância em máquinas lentas).
        alvo_senha = simples(f"Senha de {usuario}")
        fim_senha = time.monotonic() + 3.0
        while time.monotonic() < fim_senha:
            time.sleep(0.08)
            try:
                tx = self.textos()
            except RuntimeError:
                continue
            if any(simples(t) == alvo_senha or simples(t) == "entrar" for _, _, t in tx):
                break
        time.sleep(0.10)
        xdo("type", "--delay", "25", senha if senha is not None else SENHA[usuario])
        xdo("key", "Return")
        # Espera reativa até sair da tela de entrada + folga de assentamento da tela destino.
        fim_saida = time.monotonic() + 12.0
        while time.monotonic() < fim_saida:
            time.sleep(0.12)
            try:
                tx = self.textos()
            except RuntimeError:
                continue
            if not any(simples(t) == "quem esta usando?" for _, _, t in tx):
                time.sleep(0.6)
                return
        time.sleep(0.6)

    def foto(self, sufixo=""):
        caminho = os.path.join(self.fotos, self.nome + sufixo + ".png")
        subprocess.run(["import", "-window", "root", caminho], env=dict(os.environ, DISPLAY=TELA), check=True)
        return caminho

    def fechar(self):
        self.p.terminate()
        try:
            self.p.wait(10)
        except subprocess.TimeoutExpired:
            self.p.kill()
        self.log.close()


def conferir(nome, foto, textos, tem=(), nao_tem=(), igual=(), sem_igual=(), sem_percentual=False):
    """tem/nao_tem: pedaço de algum texto; igual/sem_igual: o texto inteiro;
    sem_percentual: nenhum número com % (um % de lucro ou margem)."""
    todos = [simples(t) for _, _, t in textos]
    # 016 T084: as linhas TESTE_… do despejo (ex.: TESTE_MARGEM:32, da T080) não são texto na tela; contadas, o
    # nao_tem "margem" da caixa-compra reprovava sem nada na tela dizer margem. Saem só das conferências do que NÃO
    # pode aparecer: o tem/igual continua vendo todas (o caso E da navegação guiada exige "TESTE_PILHA:3").
    visiveis = [simples(t) for _, _, t in textos if not t.startswith("TESTE_")]
    erros = []
    if sem_percentual:
        achados = [x for x in visiveis if re.search(r"\d\s*%", x)]
        if achados:
            erros.append(f"apareceu um percentual em {achados[:3]}")
    for t in tem:
        if not any(simples(t) in x for x in todos):
            erros.append(f"faltou \"{t}\"")
    for t in nao_tem:
        achados = [x for x in visiveis if simples(t) in x]
        if achados:
            erros.append(f"apareceu \"{t}\" em {achados[:3]}")
    for t in igual:
        if simples(t) not in todos:
            erros.append(f"faltou o texto \"{t}\"")
    for t in sem_igual:
        if simples(t) in visiveis:
            erros.append(f"apareceu o texto \"{t}\"")
    print(("✔ " if not erros else "✘ ") + nome + ("" if not erros else ": " + "; ".join(erros) + f" (foto: {foto})"))
    return not erros


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-d09-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-d09-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    tudo_certo = True
    try:
        filtro, compra, oleo = montar_loja(pasta)
        casos = [
            # (nome, usuário, tela, propriedades, conferências)
            ("caixa-peca", "Bia", "TelaPeca", {"produtoId": filtro},
             # 016 T084 M2 (dono, 09/12): a nota do caixa só avisa a senha, sem falar de custo nem de lucro.
             dict(tem=["Mudar o preço de venda de uma peça já cadastrada pede a senha do gerente", "Preço de revenda",
                       "100,00"],
                  nao_tem=["sobre o custo", "ficam com o gerente", "% de lucro"], sem_igual=["Custo"])),
            ("gerente-peca", "Ana", "TelaPeca", {"produtoId": filtro},
             dict(tem=["sobre o custo", "Preço de revenda"],
                  nao_tem=["Mudar o preço de venda de uma peça já cadastrada"], igual=["Custo"])),
            ("caixa-compra", "Bia", "TelaCompra", {"compraId": compra},
             # O nome da opção "pelo % de lucro de cada peça" pode aparecer;
             # nenhum valor de % nem margem.
             dict(tem=["Custo R$"], nao_tem=["margem", "sobre o custo"], sem_percentual=True)),
            ("caixa-parados", "Bia", "TelaEstoque", {"secao": "parados"},
             dict(tem=["Dinheiro parado", "só o gerente"], nao_tem=["pelo custo"])),
            ("gerente-parados", "Ana", "TelaEstoque", {"secao": "parados"},
             dict(tem=["Dinheiro parado", "pelo custo"], nao_tem=["só o gerente"])),
        ]
        for nome, usuario, tela, props, c in casos:
            r = Rustinho(pasta, tela, props, fotos, nome)
            try:
                r.entrar(usuario)
                # OLHO-1 (25/11/2026): com o olho fechado (o padrão ao entrar), custo e margem
                # somem para todos. A D-09 é sobre quem pode ver: confere com o olho aberto.
                if r.clicar("Mostrar valores"):
                    time.sleep(1)
                tudo_certo &= conferir(nome, r.foto(), r.textos(), **c)
            finally:
                r.fechar()

        # O caixa muda o preço de uma peça com custo: a tela pede a senha do
        # gerente para a regra de preço; com ela, salva (uma vez só).
        antes = preco_gravado(pasta, filtro)
        r = Rustinho(pasta, "TelaPeca", {"produtoId": filtro}, fotos, "caixa-muda-preco")
        try:
            r.entrar("Bia")
            if not r.clicar("100,00"):
                raise RuntimeError(f"não achei o preço de revenda (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "120")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-muda-preco: pede o gerente", r.foto("-1"), r.textos(),
                                   tem=["Liberar", "Autorize: mudar o preço de venda", "Vale só para isto, uma vez"])
            if preco_gravado(pasta, filtro) != antes:
                print("✘ caixa-muda-preco: gravou sem a senha do gerente")
                tudo_certo = False
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(3)
            foto = r.foto("-2")
            ok = preco_gravado(pasta, filtro) == 12000
            print(("✔ " if ok else "✘ ") + "caixa-muda-preco: com a senha, salvou R$ 120,00"
                  + ("" if ok else f" (foto: {foto})"))
            tudo_certo &= ok
            # A senha foi usada: mudar de novo pede outra vez.
            # AV-1 (notificações no alto, decisão de 15/11/2026; não é o D-09r): o aviso "Alterações salvas." reserva o
            # espaço dele no alto e, quando some (3 s), a tela volta com a animação de 140 ms. A posição do preço é
            # lida depois disso (antes, o clique chegava junto da volta e caía fora do campo). Só espera: nenhuma
            # conferência muda.
            for _ in range(40):
                if not any("Alterações salvas" in t for _, _, t in r.textos()):
                    break
                time.sleep(0.25)
            time.sleep(0.4)
            if not r.clicar("120,00"):
                raise RuntimeError(f"não achei o preço novo (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "130")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-muda-preco: a senha não ficou aberta", r.foto("-3"), r.textos(),
                                   tem=["Liberar", "mudar o preço de venda"])
            if preco_gravado(pasta, filtro) != 12000:
                print("✘ caixa-muda-preco: gravou a segunda mudança sem a senha")
                tudo_certo = False
        finally:
            r.fechar()

        # Peça sem custo: mudar o preço também pede o gerente; desistir não grava.
        antes = preco_gravado(pasta, oleo)
        r = Rustinho(pasta, "TelaPeca", {"produtoId": oleo}, fotos, "caixa-preco-sem-custo")
        try:
            r.entrar("Bia")
            if not r.clicar("30,00"):
                raise RuntimeError(f"não achei o preço do óleo (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "33")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-preco-sem-custo: pede o gerente", r.foto("-1"), r.textos(),
                                   tem=["Liberar", "mudar o preço de venda"])
            r.clicar_seta_de_cima()
            time.sleep(1.5)
            ok = preco_gravado(pasta, oleo) == antes
            print(("✔ " if ok else "✘ ") + "caixa-preco-sem-custo: desistiu, nada gravado")
            tudo_certo &= ok
        finally:
            r.fechar()

        # Configurações: a senha abre só para consultar. 0.9.15: Backup fica em
        # Simultaneidade, que pede uma senha ao entrar (vale para Duplicatas,
        # Histórico, Caixas, Backup e Fiscal); a pílula Gerente pede a dela.
        r = Rustinho(pasta, "TelaConfiguracoes", {}, fotos, "caixa-configuracoes")
        try:
            r.entrar("Bia")
            if not r.clicar("Senha do gerente"):
                raise RuntimeError(f"não achei o botão Senha do gerente (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: a senha é só para consultar", r.foto("-1"), r.textos(),
                                   tem=["Configurações da loja: autorize a consulta", "Para gravar, a senha é pedida de novo"])
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(2)
            if not r.clicar("Gerente"):
                raise RuntimeError(f"a pílula Gerente não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: a pílula Gerente pede a senha dela", r.foto("-3"), r.textos(),
                                   tem=["Gerente: autorize a consulta", "Liberar"])
            r.clicar_seta_de_cima()
            time.sleep(1)
            if not r.clicar("Simultaneidade"):
                raise RuntimeError(f"a pílula Simultaneidade não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: Simultaneidade pede a senha", r.foto("-2"), r.textos(),
                                   tem=["Simultaneidade: autorize a consulta", "Liberar"])
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(2)
            if not r.clicar("Backup"):
                raise RuntimeError(f"a subpílula Backup não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: o Backup abre sem pedir de novo", r.foto("-2b"), r.textos(),
                                   tem=["Duplicatas", "Histórico", "Caixas", "Fiscal", "Fazer backup agora"],
                                   nao_tem=["Backup: autorize", "Liberar"])
            # FALHA-05: com a mesma senha, Duplicatas e Histórico abrem sem
            # pedir de novo; a pílula Gerente continua pedindo a dela.
            for parte, texto in [("Duplicatas", "Diferenças entre caixas"), ("Histórico", "Histórico")]:
                if not r.clicar(parte):
                    raise RuntimeError(f"a subpílula {parte} não apareceu (veja {r.saida})")
                time.sleep(1.5)
                tudo_certo &= conferir(f"caixa-configuracoes: {parte} abre sem pedir de novo", r.foto("-2" + parte[0]), r.textos(),
                                       tem=[texto], nao_tem=["autorize a consulta", "Liberar"])
            if not r.clicar("Gerente"):
                raise RuntimeError(f"a pílula Gerente não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: depois da Simultaneidade, a pílula Gerente ainda pede a senha dela",
                                   r.foto("-4"), r.textos(), tem=["Gerente: autorize a consulta", "Liberar"])
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if tudo_certo else 1)


if __name__ == "__main__":
    main()
