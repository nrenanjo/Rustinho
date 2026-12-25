#!/usr/bin/env python3
"""016 T024 (N-54, S2-b, T5-2; M-69l): a gravação do PNG do "Print", pelo mesmo caminho do botão (a conferência do
destino, depois `gravar_o_cartao`, fora da linha principal), no modo `rustinho --teste-salvar-cartao <entrada.json>
<destino>` do build de teste.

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
- G12 a G14 (R2.8, R7): o destino trocado entre a conferência e a gravação (`RUSTINHO_TESTE_PRINT_PAUSA`):
  - G12: a pasta escolhida era um atalho e passou a levar a outra pasta: grava na conferida, nada na outra;
  - G13: o nome escolhido virou um link para outra pasta: sai com 4, nada na outra, o link fica e nenhum irmão sobra;
  - G14: a pasta conferida saiu do lugar e outra tomou o nome dela: sai com 4 e nada é gravado em nenhuma.
- G15: o cartão sem o QR (matriz vazia): sai com 2 e nada é gravado.
- G16: o cartão gravado é igual, ponto a ponto, ao desenhado na linha principal (`--teste-cartao-codigo`).
- G17 (R2.8; M-62, M-P8a, M-R32a): em todas as gravações acima, o código e a matriz não saem na saída do programa nem em
  arquivo da pasta pessoal (HOME e XDG), e nada passa pela pasta temporária dele.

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
import time
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09  # noqa: E402  (a conferência da rede isolada)
import telas_t024_print as print_na_tela  # noqa: E402  (a varredura do P8)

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


SAIDAS = []  # tudo o que o programa escreveu na saída, em cada gravação (G17)
PESSOAL = {}  # HOME, TMPDIR e XDG do programa, dentro da pasta temporária do roteiro (revisão 32, achado 6)


def ambiente(extra=None):
    amb = {k: v for k, v in os.environ.items() if not k.startswith("RUSTINHO_TESTE_PRINT_")}
    amb["QT_QPA_PLATFORM"] = "offscreen"
    amb.update(PESSOAL)
    amb.update(extra or {})
    return amb


def rodar(programa, entrada, destino, cwd, extra=None):
    p = subprocess.run([programa, "--teste-salvar-cartao", entrada, destino], cwd=cwd, env=ambiente(extra),
                       capture_output=True, text=True, timeout=120)
    SAIDAS.append(p.stdout + p.stderr)
    return p.returncode, (p.stderr or "").strip()[-300:]


def rodar_com_troca(programa, entrada, destino, cwd, sinais, trocar):
    """Grava em `destino` e chama `trocar()` entre a conferência e a gravação. Devolve (saída ou None, detalhe); None
    é o programa que não parou no meio (a troca não foi feita ali e o caso não provaria nada)."""
    os.makedirs(sinais)
    p = subprocess.Popen([programa, "--teste-salvar-cartao", entrada, destino], cwd=cwd,
                         env=ambiente({"RUSTINHO_TESTE_PRINT_PAUSA": sinais}),
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        limite = time.monotonic() + 60
        while not os.path.exists(os.path.join(sinais, "conferido")):
            if p.poll() is not None or time.monotonic() > limite:
                return None, "o programa não parou entre a conferência e a gravação"
            time.sleep(0.02)
        trocar()
        with open(os.path.join(sinais, "siga"), "w"):
            pass
        saida, _ = p.communicate(timeout=60)
        SAIDAS.append(saida)
        return p.returncode, saida.strip()[-300:]
    finally:
        if p.poll() is None:
            p.kill()
        p.wait()


def modo(caminho):
    return stat.S_IMODE(os.stat(caminho).st_mode)


def conteudo(caminho):
    """O desenho do PNG (os blocos IDAT, já descomprimidos), sem o que o cerca."""
    with open(caminho, "rb") as f:
        b = f.read()
    i, dados = len(PNG), b""
    while i + 8 <= len(b):
        n, tipo = int.from_bytes(b[i:i + 4], "big"), b[i + 4:i + 8]
        if tipo == b"IDAT":
            dados += b[i + 8:i + 8 + n]
        i += 12 + n
    return b[16:29], zlib.decompress(dados)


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
    temporaria = print_na_tela.estado_da_pasta(PESSOAL["TMPDIR"])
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

    # G12 (R7): o atalho da pasta trocado no meio. O cartão vai para a pasta que foi conferida.
    p = pasta("g12")
    conferida, outra, atalho = (os.path.join(p, n) for n in ("conferida", "outra", "atalho"))
    os.makedirs(conferida)
    os.makedirs(outra)
    os.symlink("conferida", atalho)

    def trocar_o_atalho():
        os.remove(atalho)
        os.symlink("outra", atalho)

    rc, err = rodar_com_troca(programa, entrada, os.path.join(atalho, "Rustinho.png"), p, os.path.join(raiz, "s12"),
                              trocar_o_atalho)
    conferir("G12: o atalho da pasta trocado no meio: grava na pasta conferida e nada na outra",
             rc == 0 and os.listdir(conferida) == ["Rustinho.png"] and os.listdir(outra) == []
             and modo(os.path.join(conferida, "Rustinho.png")) == 0o600,
             f"rc={rc} conferida={os.listdir(conferida)} outra={os.listdir(outra)} {err}")

    # G13 (R7): o nome escolhido virou um link para outra pasta no meio. Nada é gravado, em lugar nenhum. O link com o
    # endereço inteiro é o perigoso: o relativo já não abre, visto pela pasta segura.
    for tipo in ("relativo", "inteiro"):
        p = pasta("g13-" + tipo)
        conferida, outra = os.path.join(p, "conferida"), os.path.join(p, "outra")
        os.makedirs(conferida)
        os.makedirs(outra)
        alvo = os.path.join(conferida, "Rustinho.png")
        para = os.path.join("../outra" if tipo == "relativo" else outra, "Rustinho.png")
        rc, err = rodar_com_troca(programa, entrada, alvo, p, os.path.join(raiz, "s13-" + tipo),
                                  lambda alvo=alvo, para=para: os.symlink(para, alvo))
        conferir(f"G13: o nome virou um link ({tipo}) para outra pasta no meio: sai com 4 e nada é gravado",
                 rc == 4 and os.path.islink(alvo) and os.listdir(conferida) == ["Rustinho.png"]
                 and os.listdir(outra) == [],
                 f"rc={rc} conferida={os.listdir(conferida)} outra={os.listdir(outra)} {err}")

    # G14 (R7): a própria pasta conferida saiu do lugar e outra tomou o nome dela. A pessoa escolheu um lugar que já
    # não é o mesmo: nada é gravado, em nenhuma das duas.
    p = pasta("g14")
    conferida, saiu = os.path.join(p, "conferida"), os.path.join(p, "saiu")
    os.makedirs(conferida)

    def trocar_a_pasta():
        os.rename(conferida, saiu)
        os.makedirs(conferida)

    rc, err = rodar_com_troca(programa, entrada, os.path.join(conferida, "Rustinho.png"), p, os.path.join(raiz, "s14"),
                              trocar_a_pasta)
    conferir("G14: a pasta conferida saiu do lugar no meio: sai com 4 e nada é gravado",
             rc == 4 and os.listdir(conferida) == [] and os.listdir(saiu) == [],
             f"rc={rc} no nome={os.listdir(conferida)} a que saiu={os.listdir(saiu)} {err}")

    # G15: o QR que não saiu (a matriz vem vazia do núcleo).
    p = pasta("g15")
    with open(entrada, encoding="utf-8") as f:
        dados = json.load(f)
    dados["matriz"] = []
    sem_qr = os.path.join(raiz, "entrada_sem_qr.json")
    with open(sem_qr, "w", encoding="utf-8") as f:
        json.dump(dados, f)
    rc, err = rodar(programa, sem_qr, os.path.join(p, "Rustinho.png"), p)
    conferir("G15: o cartão sem o QR: sai com 2 e nada é gravado", rc == 2 and os.listdir(p) == [],
             f"rc={rc} {os.listdir(p)} {err}")

    # G16 (R2.8): o cartão desenhado fora da linha principal é o mesmo.
    p = pasta("g16")
    rc, err = rodar(programa, entrada, os.path.join(p, "gravado.png"), p)
    d = subprocess.run([programa, "--teste-cartao-codigo", entrada, os.path.join(p, "desenhado.png"),
                        os.path.join(p, "plano.json")], cwd=p, env=ambiente(), capture_output=True, text=True,
                       timeout=120)
    iguais = rc == 0 and d.returncode == 0 and conteudo(os.path.join(p, "gravado.png")) == conteudo(
        os.path.join(p, "desenhado.png"))
    conferir("G16: o cartão gravado é igual ao desenhado na linha principal", iguais,
             f"rc={rc} e {d.returncode} {err} {(d.stderr or '').strip()[-300:]}")

    # G17: o código em nenhum outro lugar. A pasta temporária não pode nem mudar (um arquivo feito ali e movido depois
    # muda a data dela).
    with open(entrada, encoding="utf-8") as f:
        dados = json.load(f)
    saida = "\n".join(SAIDAS)
    na_saida = [n for n, trechos in (("código", [dados["codigo"], dados["codigo"].replace("-", "")]), ("matriz", dados["matriz"]))
                if any(x in saida for x in trechos)]
    conferir("G17: a saída do programa sem o código e sem a matriz", SAIDAS and not na_saida, f"tem: {na_saida}")
    print_na_tela.nao_lidos.clear()
    pessoais = list(print_na_tela.arquivos([PESSOAL["HOME"]]))
    com_codigo = [os.path.relpath(c, raiz) for c in pessoais if print_na_tela.tem_o_codigo(c, dados["codigo"]) is not False]
    conferir("G17: a pasta pessoal do programa sem o código e sem a matriz",
             not com_codigo and not print_na_tela.nao_lidos, f"{com_codigo} {print_na_tela.nao_lidos}")
    conferir("G17: nada passou pela pasta temporária do programa",
             print_na_tela.estado_da_pasta(PESSOAL["TMPDIR"]) == temporaria, f"{os.listdir(PESSOAL['TMPDIR'])}")

    print(f"RESULTADO: {certos} certos, {errados} errados")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
