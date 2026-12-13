"""016 T073 (revisão 12, B1): todo teste de `app/testes` roda na CI.

Os testes de contraste da T073 (`contraste_*.py`) e outros testes soltos existiam, passavam aqui e não rodavam em
nenhuma CI: um defeito que eles pegam passaria calado. Este teste confere, só lendo os arquivos, que cada
`app/testes/*.py` é chamado pela CI de um destes jeitos:

- `telas_*.py`, `geometria_telas.py` e `qml_*.py`: pelo `.github/scripts/particionar_telas.py` e pelo passo
  "Testes de QML" do `validar.yml`;
- qualquer outro: por um padrão `app/testes/<padrão>.py` escrito no `validar.yml`;
- ou está na lista FERRAMENTAS abaixo, com o motivo (não é teste: fotografa, mede ou precisa do programa montado).

Revisão 13 (ressalva 3): comentário no `validar.yml` não conta como chamada; um `telas_*.py` que o
`particionar_telas.py` põe no EXCLUIDOS não roda na CI, então precisa estar em FERRAMENTAS com o motivo; motivo vazio
não vale; os `.sh` de `app/testes` entram na conferência como os `.py`.

Uso: python3 -I app/testes/estatico_ci_cobre_os_testes.py [raiz]   (código 0 = tudo coberto; 1 = algum de fora)
"""

import fnmatch
import os
import re
import sys

# Não são testes da CI. Cada um com o motivo; um arquivo novo nunca entra aqui sem motivo.
FERRAMENTAS = {
    "_aux_nucleo.py": "módulo auxiliar dos roteiros de tela (importado, não roda sozinho)",
    "capturas_t042.py": "só tira fotos para a conferência manual da T042",
    "conferir_t042.py": "confere as fotos do capturas_t042.py (precisa delas)",
    "medir_quadros_t089.py": "bancada de medida da rolagem (mede, não aprova nem reprova)",
    "validacao_visual_0918.py": "roda no programa MONTADO antes de publicar, não na árvore",
    # Os do EXCLUIDOS do particionar_telas.py (só pelo executor, com o motivo escrito lá também).
    "telas_seletor_nativo.py": "precisa do portal do KDE numa sessão própria; só pelo executor, à mão",
    "telas_beta_t023_l5_campanha.py": "a campanha L5 leva ~30 min por Qt e estoura a unidade da CI; só pelo executor",
    "telas_beta_t023_dados_dev2.py": "precisa da loja montada pela etiqueta v0.9.19-dev.2; só pelo executor",
    "telas_t023_fechamento.py": "monta 9000 notas e pode sair inconclusivo (2) pelo tempo; só pelo executor",
    "telas_t023_cartao.py": "precisa do build de teste (--teste-cartao-codigo) e da entrada do núcleo; só pelo executor",
    "telas_t024_print.py": "precisa do build de teste (--teste-destino-salvar) e do programa da loja; só pelo executor",
    "t024_gravacao.py": "precisa do build de teste (--teste-salvar-cartao); só pelo executor",
    "telas_luz_guia_temas.py": "aposentado na T077 (mede a luz antiga); o qml_luz_escolher.py usa funções dele",
    "janela_que_nao_carrega.sh": "monta uma cópia do programa com erro de propósito no Main.qml; só pelo executor",
}

MOTIVO_MINIMO = 10  # letras: um motivo de verdade, não "" nem "x"


def sem_comentarios(texto):
    """O validar.yml sem as linhas de comentário nem o comentário no fim da linha (` # ...`)."""
    linhas = []
    for linha in texto.splitlines():
        if linha.lstrip().startswith("#"):
            continue
        linhas.append(re.sub(r"\s#.*$", "", linha))
    return "\n".join(linhas)


def excluidos(particionar):
    """Os nomes do conjunto EXCLUIDOS do particionar_telas.py (None se não achar)."""
    m = re.search(r"^EXCLUIDOS\s*=\s*\{(.*?)^\}", particionar, re.S | re.M)
    if not m:
        return None
    corpo = "\n".join(l for l in m.group(1).splitlines() if not l.lstrip().startswith("#"))
    return set(re.findall(r'"([^"]+\.py)"', corpo))


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else os.path.normpath(os.path.join(os.path.dirname(__file__), "..", ".."))
    with open(os.path.join(raiz, ".github", "workflows", "validar.yml"), encoding="utf-8") as f:
        ci = sem_comentarios(f.read())
    with open(os.path.join(raiz, ".github", "scripts", "particionar_telas.py"), encoding="utf-8") as f:
        particionar = f.read()
    # Os padrões que a CI chama: `app/testes/<algo>.py` no validar.yml (com * ou nome fixo).
    padroes = set(re.findall(r"app/testes/([A-Za-z0-9_*.\-]+\.(?:py|sh))", ci))
    for p in ("telas_*.py", "geometria_telas.py", "qml_*.py"):
        if f'"{p}"' in particionar:
            padroes.add(p)
    exc = excluidos(particionar)
    if exc is None:
        print("FALHA: INSTRUMENTAÇÃO: não achei o EXCLUIDOS no particionar_telas.py")
        sys.exit(2)
    fora = []
    for nome in sorted(os.listdir(os.path.join(raiz, "app", "testes"))):
        if not nome.endswith((".py", ".sh")) or nome in FERRAMENTAS:
            continue
        if nome in exc or not any(fnmatch.fnmatch(nome, p) for p in padroes):
            fora.append(nome)
    for nome in fora:
        print(f"FALHA: app/testes/{nome} não roda em nenhuma CI (nem está em FERRAMENTAS com motivo)")
    sem_motivo = [n for n, m in FERRAMENTAS.items() if len(m.strip()) < MOTIVO_MINIMO]
    for nome in sem_motivo:
        print(f"FALHA: FERRAMENTAS tem {nome} sem motivo de verdade")
    fora += sem_motivo
    sumidas = [n for n in FERRAMENTAS if not os.path.exists(os.path.join(raiz, "app", "testes", n))]
    for nome in sumidas:
        print(f"FALHA: FERRAMENTAS cita {nome}, que não existe mais")
    print(f"RESULTADO: {len(fora) + len(sumidas)} falha(s); padrões da CI: {', '.join(sorted(padroes))}")
    sys.exit(1 if fora or sumidas else 0)


if __name__ == "__main__":
    main()
