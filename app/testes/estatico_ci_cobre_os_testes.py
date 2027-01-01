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

O passo "Testes de QML" também precisa do Qt certo e da proteção da coleta de memória (PASSO_DE_QML).

Uso: python3 -I app/testes/estatico_ci_cobre_os_testes.py [raiz]   (código 0 = tudo coberto; 1 = algum de fora)
"""

import fnmatch
import os
import re
import sys

# Não são testes da CI. Cada um com o motivo; um arquivo novo nunca entra aqui sem motivo.
FERRAMENTAS = {
    # Dev4 de computador. Correspondem às três exclusões de particionar_telas.
    "telas_i8_busca_celular.py": "roteiro exclusivo de celular, fora do escopo de Windows e Linux",
    "telas_i8_revisao.py": "roteiro exclusivo de celular, fora do escopo de Windows e Linux",
    "telas_toque_celular.py": "roteiro exclusivo de celular, fora do escopo de Windows e Linux",
    "_aux_nucleo.py": "módulo auxiliar dos roteiros de tela (importado, não roda sozinho)",
    "_abismo_piloto.py": "módulo auxiliar dos telas_abismo_*.py (importado, não roda sozinho)",
    "capturas_t042.py": "só tira fotos para a conferência manual da T042",
    "conferir_t042.py": "confere as fotos do capturas_t042.py (precisa delas)",
    "medir_quadros_t089.py": "bancada de medida da rolagem (mede, não aprova nem reprova)",
    "medir_quadros_abismo.py": "bancada de medida do abismo (o tempo é o da máquina; vale na tela de verdade)",
    "validacao_visual_0918.py": "roda no programa MONTADO antes de publicar, não na árvore",
    # Os do EXCLUIDOS do particionar_telas.py (só pelo executor, com o motivo escrito lá também).
    "telas_seletor_nativo.py": "precisa do portal do KDE numa sessão própria; só pelo executor, à mão",
    "telas_beta_t023_l5_campanha.py": "a campanha L5 leva ~30 min por Qt e estoura a unidade da CI; só pelo executor",
    "telas_beta_t023_dados_dev2.py": "aposentado na 0.9.20: a loja da 0.9.19-dev.2 não abre mais (decisão do proprietário)",
    "telas_t023_fechamento.py": "monta 9000 notas e pode sair inconclusivo (2) pelo tempo; só pelo executor",
    "telas_t023_cartao.py": "precisa do build de teste (--teste-cartao-codigo) e da entrada do núcleo; só pelo executor",
    "telas_t024_print.py": "precisa do build de teste (--teste-destino-salvar) e do programa da loja; só pelo executor",
    "telas_busca_inicio_t120.py": "requer --diagnostico-lista=inicio-t120 e a loja de 20 mil peças, medido isoladamente",
    "t024_gravacao.py": "precisa do build de teste (--teste-salvar-cartao); só pelo executor",
    "print_ao_fechar.py": "precisa do build de teste (--teste-fechar-gravando); só pelo executor",
    "telas_luz_guia_temas.py": "aposentado na T077 (mede a luz antiga); o qml_luz_escolher.py usa funções dele",
    "janela_que_nao_carrega.sh": "monta uma cópia do programa com erro de propósito no Main.qml; só pelo executor",
}

# O que o passo "Testes de QML" precisa para medir o Rustinho, e não o Qt da máquina da CI.
PASSO_DE_QML = {
    'QMAKE="$QT_ROOT_DIR/bin/qmake"': "os testes que compilam ajuda em C++ usariam o Qt do sistema",
    "export QV4_GC_TIMELIMIT=3600000": "sem a proteção do coleta.cpp, a coleta do Qt 6.8 derruba um teste de vez em quando",
    'if [ "$nome" = qml_coleta_do_qt ]; then\n              unset QV4_GC_TIMELIMIT':
        "o qml_coleta_do_qt prova a proteção do programa, e não pode recebê-la pronta",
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
    passo = re.search(r"- name: Testes de QML.*?(?=\n      - |\Z)", ci, re.S)
    for trecho, motivo in PASSO_DE_QML.items():
        if not passo or trecho not in passo.group(0):
            print(f"FALHA: o passo Testes de QML não tem {trecho.split(chr(10))[0]!r}: {motivo}")
            fora.append(trecho)
    sumidas = [n for n in FERRAMENTAS if not os.path.exists(os.path.join(raiz, "app", "testes", n))]
    for nome in sumidas:
        print(f"FALHA: FERRAMENTAS cita {nome}, que não existe mais")
    print(f"RESULTADO: {len(fora) + len(sumidas)} falha(s); padrões da CI: {', '.join(sorted(padroes))}")
    sys.exit(1 if fora or sumidas else 0)


if __name__ == "__main__":
    main()
