#!/usr/bin/env python3
"""Confere o auxiliar da tela virtual (tela_virtual.py), sem abrir tela: Xvfb e xdotool de mentira no PATH.
Também reprova roteiro (.py, .sh e YAML) que abra o Xvfb ou chame o mouse por fora do auxiliar, e job de CI que
use o auxiliar sem baixá-lo."""
import os
import re
import stat
import subprocess
import sys
import tempfile

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
import tela_virtual  # noqa: E402
import telas_t081_escolha  # noqa: E402
import telas_t024b_abertura  # noqa: E402


def falso(pasta, nome, corpo):
    caminho = os.path.join(pasta, nome)
    with open(caminho, "w") as f:
        f.write("#!/bin/sh\n" + corpo + "\n")
    os.chmod(caminho, stat.S_IRWXU)


falhas = []
with tempfile.TemporaryDirectory() as pasta:
    os.environ["PATH"] = pasta + os.pathsep + os.environ["PATH"]
    for ajuda, esperado in (("-crtcs n[@WxH]  CRTC count", ["-crtcs", "1"]), ("-screen scrn WxHxD", [])):
        falso(pasta, "Xvfb", f"echo '{ajuda}' >&2")
        tela_virtual.opcoes.cache_clear()
        if tela_virtual.xvfb(":9", "1920x1080x24") != ["Xvfb", ":9", "-screen", "0", "1920x1080x24", *esperado]:
            falhas.append(f"opções do Xvfb erradas para a ajuda {ajuda!r}")
    # O ponteiro de mentira para em x=1279, como no monitor de 1280.
    falso(pasta, "xdotool", '[ "$1" = getmouselocation ] && printf "X=1279\\nY=500\\nSCREEN=0\\n"; exit 0')
    tela_virtual.xdotool(["mousemove", "1279", "500", "click", "1"])
    tela_virtual.xdotool(["key", "Escape"])
    try:
        tela_virtual.xdotool(["mousemove", "1900", "500", "click", "1"])
        falhas.append("o ponteiro não chegou a x=1900 e nada falhou")
    except tela_virtual.PonteiroNaoChegou:
        pass
    # O clique que fecha o programa (T3 da T024b): sem cliente, o Xvfb recomeça e o ponteiro volta ao centro. Tem de ser
    # conferido antes do clique, e o ponteiro preso no caminho continua reprovando, sem clicar.
    falso(pasta, "xdotool", f'''cd "{pasta}"
[ "$1" = getmouselocation ] && {{ cat onde; exit 0; }}
[ "$1" = mousemove ] && {{ [ -e preso ] || printf "X=$2\\nY=$3\\n" > onde; shift 3; }}
[ "$1" = click ] && {{ echo click >> cliques; printf "X=720\\nY=500\\n" > onde; }}
exit 0''')

    class TelaDeErro:
        def textos_para_clicar(self):
            return [(300, 200, "Tentar de novo"), (396, 429, "Fechar o Rustinho")]

    def cliques():
        caminho = os.path.join(pasta, "cliques")
        return len(open(caminho).readlines()) if os.path.exists(caminho) else 0

    try:
        if not telas_t024b_abertura.tocar_no_que_fecha(TelaDeErro(), "Fechar o Rustinho") or cliques() != 1:
            falhas.append("o botão que fecha o programa não recebeu um clique")
    except tela_virtual.PonteiroNaoChegou as erro:
        falhas.append(f"o clique que fecha o programa virou falha do ponteiro: {erro}")
    open(os.path.join(pasta, "preso"), "w").close()
    try:
        telas_t024b_abertura.tocar_no_que_fecha(TelaDeErro(), "Fechar o Rustinho")
        falhas.append("o ponteiro ficou preso antes do botão que fecha e nada falhou")
    except tela_virtual.PonteiroNaoChegou:
        if cliques() != 1:
            falhas.append("clicou com o ponteiro fora do botão que fecha")
    # `Xvfb -help` travado: tem de desistir, não esperar para sempre.
    falso(pasta, "Xvfb", "exec sleep 5")
    tela_virtual.opcoes.cache_clear()
    tela_virtual.TEMPO_DA_AJUDA = 0.3
    try:
        tela_virtual.opcoes()
        falhas.append("Xvfb -help travado e nenhum tempo-limite")
    except subprocess.TimeoutExpired:
        pass

# T081 e T083 usam a mesma escolha. Uma leitura durante a rolagem não é o alvo final.
# A presença do visto desloca o texto dentro do botão. Sem o visto, os dois centros coincidem.
class EscolhaEmMovimento:
    def __init__(self, aceita):
        self.aceita = aceita
        self.leituras = 0
        self.toques = []

    def textos_para_clicar(self):
        self.leituras += 1
        y = 656 if self.leituras == 1 else 632
        marcado = self.aceita and self.toques == [(424, 632)]
        return [(640, 517, "GEO:fundoDaJanelinha:280,289,720,455"),
                (424, 428, "Ficar com o de agora"), (437, 428, "Ficar com o de agora"),
                (363, y - 105, "Local"), (424, y, "Ficar com o de agora"),
                (437 if marcado else 424, y, "Ficar com o de agora")]

    def clicar_em(self, x, y):
        self.toques.append((x, y))


for aceita in (True, False):
    tela = EscolhaEmMovimento(aceita)
    confirmou = telas_t081_escolha.escolher(tela, "Local", "Ficar com o de agora")
    if tela.toques != [(424, 632)] or confirmou != aceita:
        falhas.append(f"escolha no rascunho com a lista rolando: toques={tela.toques}, aceitou={aceita}, confirmou={confirmou}")


proibido = re.compile(r'\[\s*"Xvfb",|\["xdotool",\s*(\*|"mousemove")')
for nome in sorted(os.listdir(AQUI)):
    if nome.endswith(".py") and nome not in ("tela_virtual.py", os.path.basename(__file__)):
        with open(os.path.join(AQUI, nome), encoding="utf-8") as f:
            texto = f.read()
        for n, linha in enumerate(texto.splitlines(), 1):
            if proibido.search(linha):
                falhas.append(f"{nome}:{n}: use o tela_virtual")
        # Sem a própria pasta no sys.path antes dele, `python3 -I` não acha o auxiliar.
        usa = re.search(r"^import tela_virtual\b", texto, re.M)
        if usa and not re.search(
                r"^sys\.path\.(insert|append)\(.*(__file__|\bAQUI\b)"
                r"|^sys\.path\[:0\] = \[str\((AQUI|Path\(__file__\)\.resolve\(\)\.parent)\)[,\]]", texto[:usa.start()], re.M):
            falhas.append(f"{nome}: ponha a pasta do roteiro no sys.path antes do import tela_virtual")

# Os roteiros de shell e os YAML da CI.
RAIZ = os.path.dirname(os.path.dirname(AQUI))
abre = re.compile(r"(?:^|[;&|(]|\brun:)\s*(?:Xvfb|xvfb-run)\s")
com_opcoes = re.compile(r"\$\(python3 [^)]*(?:tela_virtual\.py|\$VIRTUAL)")


def baixa_o_auxiliar(job):
    """O job (lista de linhas) não usa sparse-checkout, ou o sparse-checkout dele traz o auxiliar."""
    for i, linha in enumerate(job):
        m = re.match(r"(\s*)sparse-checkout:\s*(.*)", linha)
        if not m:
            continue
        itens = [m[2]]
        if m[2].startswith("|"):
            itens = []
            for seguinte in job[i + 1:]:
                if len(seguinte) - len(seguinte.lstrip()) <= len(m[1]):
                    break
                itens.append(seguinte.strip().lstrip("/"))
        if {"app", "app/testes"} & set(itens):
            return True
        # Um arquivo solto na lista só vale fora do modo "cone".
        return "app/testes/tela_virtual.py" in itens and any(
            re.match(r"\s*sparse-checkout-cone-mode:\s*false\b", x) for x in job)
    return True


for base in ("app", "scripts", ".github"):
    for pasta, _, nomes in os.walk(os.path.join(RAIZ, base)):
        for nome in sorted(nomes):
            if not nome.endswith((".sh", ".yml", ".yaml")):
                continue
            caminho = os.path.join(pasta, nome)
            rel = os.path.relpath(caminho, RAIZ)
            with open(caminho, encoding="utf-8") as f:
                linhas = f.read().splitlines()
            for n, linha in enumerate(linhas, 1):
                if linha.lstrip().startswith("#"):
                    continue
                if abre.search(linha) and not com_opcoes.search(linha):
                    falhas.append(f"{rel}:{n}: Xvfb sem as opções do tela_virtual")
                if re.search(r"\bxdotool\s+mousemove\b", linha) and not any(
                        " conferir " in x for x in linhas[n - 1:n + 2]):
                    falhas.append(f"{rel}:{n}: mousemove sem conferir o ponteiro")
            if nome.endswith((".yml", ".yaml")):
                # Cada job começa numa chave com dois espaços de recuo.
                inicios = [i for i, x in enumerate(linhas) if re.match(r"  [\w-]+:\s*$", x)]
                for a, b in zip(inicios, inicios[1:] + [len(linhas)]):
                    job = linhas[a:b]
                    if any("app/testes/tela_virtual.py" in x and "python3" in x for x in job) \
                            and not baixa_o_auxiliar(job):
                        falhas.append(f"{rel}: o job {linhas[a].strip()} usa o tela_virtual.py e não o baixa "
                                      "(sparse-checkout)")

for falha in falhas:
    print("REPROVADO:", falha)
print(f"tela virtual: {len(falhas)} falha(s)")
sys.exit(1 if falhas else 0)
