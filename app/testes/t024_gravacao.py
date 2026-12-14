#!/usr/bin/env python3
"""016 T024 (N-54, S2-b, T5-2; M-69l): a gravação do PNG do "Print", pela mesma função do botão
(`rustinho_salvar_cartao`), no modo `rustinho --teste-salvar-cartao <entrada.json> <destino>` do build de teste.

- G1: caminho relativo ou de rede (`//servidor/…`): sai com 1 e nada aparece.
- G2: arquivo novo: sai com 0; PNG de 2400 × 1500; permissão 0600; nenhum irmão sobrando na pasta.
- G3: sobrescrever um PNG 0644: sai com 0; o conteúdo muda e a permissão passa a 0600 (M-69l).
- G4: a falha no meio (`RUSTINHO_TESTE_PRINT_FALHA=meio`): sai com 4; o arquivo antigo fica igual (bytes e
  permissão) e nenhum irmão sobra (a troca é de uma vez, pelo QSaveFile).
- G5: o teto (`RUSTINHO_TESTE_PRINT_TETO=1000`): sai com 3 e nada é gravado.
- G6: dados fora do formato (código errado): sai com 2 e nada é gravado.
- G7: pasta que não existe: sai com 4 e nada aparece.
- G8: entrada que não abre: sai com 13.
- G9 (revisão 36, m7): o destino é uma pasta: sai com 4 e a pasta fica igual.
- G10 (m7): o destino é um link: grava no alvo (0600) e o link continua.
- G11 (m7): sobrescrever um PNG 0444: grava com 0600 ou recusa com 4 sem mexer; nenhum irmão sobra.

Uso:
    RUSTINHO_PROGRAMA=<rustinho do build de teste> RUSTINHO_T023_ENTRADA=<entrada.json do núcleo> \\
        python3 app/testes/t024_gravacao.py
Sai com 0 (tudo certo), 1 (algo errado) ou 2 (inconclusivo: sem o programa ou sem a entrada).
"""

import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09  # noqa: E402  (a conferência da rede isolada)

PNG = b"\x89PNG\r\n\x1a\n"
certos, errados = 0, 0


def conferir(nome, ok, detalhe=""):
    global certos, errados
    if ok:
        certos += 1
        print(f"✔ {nome}")
    else:
        errados += 1
        print(f"✘ {nome} ({detalhe})")


PESSOAL = {}  # HOME, TMPDIR e XDG do programa, dentro da pasta temporária do roteiro (revisão 32, achado 6)


def rodar(programa, entrada, destino, cwd, extra=None):
    amb = {k: v for k, v in os.environ.items() if not k.startswith("RUSTINHO_TESTE_PRINT_")}
    amb["QT_QPA_PLATFORM"] = "offscreen"
    amb.update(PESSOAL)
    amb.update(extra or {})
    p = subprocess.run([programa, "--teste-salvar-cartao", entrada, destino], cwd=cwd, env=amb,
                       capture_output=True, text=True, timeout=120)
    return p.returncode, (p.stderr or "").strip()[-300:]


def modo(caminho):
    return stat.S_IMODE(os.stat(caminho).st_mode)


def tamanho_png(caminho):
    with open(caminho, "rb") as f:
        b = f.read(24)
    if not b.startswith(PNG):
        return None
    return int.from_bytes(b[16:20], "big"), int.from_bytes(b[20:24], "big")


def main():
    programa = os.environ.get("RUSTINHO_PROGRAMA", "")
    entrada = os.environ.get("RUSTINHO_T023_ENTRADA", "")
    if not os.path.isfile(programa) or not os.path.isfile(entrada):
        print(f"? INCONCLUSIVO: sem o programa ({programa!r}) ou sem a entrada do núcleo ({entrada!r})")
        return 2
    # Revisão 32, achado 6: só na rede isolada (como os roteiros de tela; na CI, a máquina descartável, não se exige).
    fora = telas_d09.interfaces_fora_do_isolamento() if os.environ.get("CI") != "true" else []
    if fora:
        print(f"? INCONCLUSIVO: a rede não está isolada ({', '.join(fora)}). Rode pelo executor confinado ou pelo "
              "rodar_isolado.sh.")
        return 2
    raiz = tempfile.mkdtemp(prefix="rustinho-t024-gravacao-")
    try:
        return conferencias(programa, entrada, raiz)
    finally:
        shutil.rmtree(raiz, ignore_errors=True)


def conferencias(programa, entrada, raiz):
    casa = os.path.join(raiz, "casa")
    PESSOAL.update({"HOME": casa, "TMPDIR": os.path.join(casa, "tmp"), "XDG_CACHE_HOME": os.path.join(casa, ".cache"),
                    "XDG_CONFIG_HOME": os.path.join(casa, ".config"),
                    "XDG_DATA_HOME": os.path.join(casa, ".local", "share")})
    os.makedirs(PESSOAL["TMPDIR"])
    # Revisão 32, achado 6: a guarda do build de teste. O programa da loja não conhece o `--teste-salvar-cartao` e
    # abriria a janela; o de teste, com uma entrada que não existe, sai na hora com 13.
    try:
        rc, _ = rodar(programa, os.path.join(raiz, "sem-entrada.json"), os.path.join(raiz, "guarda.png"), raiz)
    except subprocess.TimeoutExpired:
        rc = None
    if rc != 13:
        print(f"? INCONCLUSIVO: o programa não respondeu como o build de teste (saída {rc}, esperado 13)")
        return 2

    def pasta(nome):
        p = os.path.join(raiz, nome)
        os.makedirs(p)
        return p

    # G1: relativo e de rede.
    p = pasta("g1")
    rc, err = rodar(programa, entrada, "Rustinho.png", p)
    conferir("G1: caminho relativo: sai com 1 e nada aparece", rc == 1 and os.listdir(p) == [], f"rc={rc} {os.listdir(p)} {err}")
    rc, err = rodar(programa, entrada, "//servidor/pasta/Rustinho.png", p)
    conferir("G1: caminho de rede (//servidor): sai com 1 e nada aparece", rc == 1 and os.listdir(p) == [],
             f"rc={rc} {os.listdir(p)} {err}")

    # G2: arquivo novo.
    p = pasta("g2")
    alvo = os.path.join(p, "Rustinho-2026-12-09.png")
    rc, err = rodar(programa, entrada, alvo, p)
    existe = os.path.isfile(alvo)
    conferir("G2: arquivo novo: sai com 0", rc == 0 and existe, f"rc={rc} {err}")
    if existe:
        conferir("G2: PNG de 2400 × 1500", tamanho_png(alvo) == (2400, 1500), f"{tamanho_png(alvo)}")
        conferir("G2: permissão 0600", modo(alvo) == 0o600, oct(modo(alvo)))
    conferir("G2: nenhum irmão sobrando na pasta", sorted(os.listdir(p)) == (["Rustinho-2026-12-09.png"] if existe else []),
             f"{os.listdir(p)}")

    # G3: sobrescrever um PNG 0644 (M-69l).
    p = pasta("g3")
    alvo = os.path.join(p, "Rustinho.png")
    with open(alvo, "wb") as f:
        f.write(PNG + b"antigo")
    os.chmod(alvo, 0o644)
    rc, err = rodar(programa, entrada, alvo, p)
    with open(alvo, "rb") as f:
        novo = f.read()
    conferir("G3: sobrescrever: sai com 0 e o conteúdo é o cartão", rc == 0 and novo != PNG + b"antigo"
             and tamanho_png(alvo) == (2400, 1500), f"rc={rc} {len(novo)} bytes {err}")
    conferir("G3: o 0644 passa a 0600", modo(alvo) == 0o600, oct(modo(alvo)))
    conferir("G3: nenhum irmão sobrando na pasta", os.listdir(p) == ["Rustinho.png"], f"{os.listdir(p)}")

    # G4: a falha no meio deixa o antigo igual.
    p = pasta("g4")
    alvo = os.path.join(p, "Rustinho.png")
    antigo = PNG + b"o cartao antigo"
    with open(alvo, "wb") as f:
        f.write(antigo)
    os.chmod(alvo, 0o640)
    rc, err = rodar(programa, entrada, alvo, p, {"RUSTINHO_TESTE_PRINT_FALHA": "meio"})
    with open(alvo, "rb") as f:
        depois = f.read()
    conferir("G4: a falha no meio sai com 4", rc == 4, f"rc={rc} {err}")
    conferir("G4: o arquivo antigo fica igual (bytes e permissão)", depois == antigo and modo(alvo) == 0o640,
             f"{len(depois)} bytes, {oct(modo(alvo))}")
    conferir("G4: nenhum irmão sobrando na pasta", os.listdir(p) == ["Rustinho.png"], f"{os.listdir(p)}")

    # G5: o teto.
    p = pasta("g5")
    alvo = os.path.join(p, "Rustinho.png")
    rc, err = rodar(programa, entrada, alvo, p, {"RUSTINHO_TESTE_PRINT_TETO": "1000"})
    conferir("G5: maior que o teto: sai com 3 e nada é gravado", rc == 3 and os.listdir(p) == [],
             f"rc={rc} {os.listdir(p)} {err}")

    # G6: dados fora do formato.
    p = pasta("g6")
    with open(entrada, encoding="utf-8") as f:
        dados = json.load(f)
    dados["codigo"] = "XXXX-YYYY"
    ruim = os.path.join(raiz, "entrada_ruim.json")
    with open(ruim, "w", encoding="utf-8") as f:
        json.dump(dados, f)
    rc, err = rodar(programa, ruim, os.path.join(p, "Rustinho.png"), p)
    conferir("G6: código fora do formato: sai com 2 e nada é gravado", rc == 2 and os.listdir(p) == [],
             f"rc={rc} {os.listdir(p)} {err}")

    # G7: pasta que não existe.
    p = pasta("g7")
    rc, err = rodar(programa, entrada, os.path.join(p, "nao-existe", "Rustinho.png"), p)
    conferir("G7: pasta que não existe: sai com 4 e nada aparece", rc == 4 and os.listdir(p) == [],
             f"rc={rc} {os.listdir(p)} {err}")

    # G8: entrada que não abre.
    p = pasta("g8")
    rc, err = rodar(programa, os.path.join(raiz, "sem-entrada.json"), os.path.join(p, "Rustinho.png"), p)
    conferir("G8: entrada que não abre: sai com 13", rc == 13 and os.listdir(p) == [], f"rc={rc} {err}")

    # G9 (revisão 36, m7): o destino é uma pasta. Não grava, sai com 4 e a pasta fica como estava.
    p = pasta("g9")
    alvo = os.path.join(p, "Rustinho.png")
    os.makedirs(os.path.join(alvo, "dentro"))
    rc, err = rodar(programa, entrada, alvo, p)
    conferir("G9: o destino é uma pasta: sai com 4 e a pasta fica igual",
             rc == 4 and os.path.isdir(alvo) and os.listdir(alvo) == ["dentro"] and os.listdir(p) == ["Rustinho.png"],
             f"rc={rc} {os.listdir(p)} {err}")

    # G10 (m7): o destino é um link para um PNG da mesma pasta. O QSaveFile grava no alvo: o link continua link, o
    # alvo vira o cartão (0600), e nenhum irmão sobra.
    p = pasta("g10")
    real = os.path.join(p, "real.png")
    with open(real, "wb") as f:
        f.write(PNG + b"antigo")
    os.chmod(real, 0o644)
    link = os.path.join(p, "link.png")
    os.symlink("real.png", link)
    rc, err = rodar(programa, entrada, link, p)
    e_link = os.path.islink(link)
    print(f"MEDIDA G10: rc={rc}, link continua link={e_link}, na pasta={sorted(os.listdir(p))}")
    conferir("G10: o destino é um link: grava no alvo e o link continua",
             rc == 0 and e_link and tamanho_png(real) == (2400, 1500) and modo(real) == 0o600
             and sorted(os.listdir(p)) == ["link.png", "real.png"], f"rc={rc} {sorted(os.listdir(p))} {err}")

    # G11 (m7): sobrescrever um PNG 0444. As duas saídas seguras valem, conforme quem roda pode ou não escrever nele
    # (o root do namespace pode): gravar o cartão com 0600 (sai com 0), ou recusar com 4 e deixar o antigo igual.
    # Em nenhuma sobra irmão.
    p = pasta("g11")
    alvo = os.path.join(p, "Rustinho.png")
    antigo = PNG + b"somente leitura"
    with open(alvo, "wb") as f:
        f.write(antigo)
    os.chmod(alvo, 0o444)
    rc, err = rodar(programa, entrada, alvo, p)
    with open(alvo, "rb") as f:
        depois = f.read()
    gravou = rc == 0 and tamanho_png(alvo) == (2400, 1500) and modo(alvo) == 0o600
    recusou = rc == 4 and depois == antigo and modo(alvo) == 0o444
    print(f"MEDIDA G11: rc={rc}, gravou={gravou}, recusou={recusou}")
    conferir("G11: o PNG 0444: grava com 0600 ou recusa sem mexer", (gravou or recusou) and os.listdir(p) == ["Rustinho.png"],
             f"rc={rc} {len(depois)} bytes {oct(modo(alvo))} {os.listdir(p)} {err}")

    print(f"RESULTADO: {certos} certos, {errados} errados")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
