#!/usr/bin/env python3
"""T081 F5 (0.9.20, dono 09/12): o rascunho retomado e o cadastro mudado depois, campo a campo.

No binário real (Qt/QML em Xvfb), na peça "Pastilha de freio" da loja de teste:
  1. Ana muda o código original (ORIG-1 → ORIG-RASC) e o local (PRAT-A → PRAT-RASC) e anota (Esc → Anotar).
     Depois, por fora, o cadastro muda os mesmos dois campos (ORIG-CAD, PRAT-CAD) e também a marca (MARCA-CAD),
     que o rascunho não tinha mexido.
  2. Nos Rascunhos, Continuar abre a janelinha "O cadastro mudou" só com os dois campos mudados nos dois lados
     (a marca não aparece: mudou de um lado só). Sem o aviso vermelho. "Continuar" não anda sem as duas escolhas.
  3. Ana escolhe "Usar o anotado" no código original e "Ficar com o de agora" no local: a ficha mostra ORIG-RASC,
     PRAT-CAD e a marca nova MARCA-CAD (antes da F5 o rascunho voltava inteiro e a marca nova se perdia). Salvar
     (F2) grava os três.
  4. Outro rascunho com conflito; na janelinha, Esc fecha sem escolher: volta aos Rascunhos, nada muda no
     cadastro e o rascunho continua lá (nada se perde).

    RUSTINHO_TELA=:97 python3 app/testes/telas_t081_escolha.py [pasta para as fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_navegacao_casos as nav  # noqa: E402
import tela_virtual  # noqa: E402

TELA = nav.TELA
CABECALHO = "Fichas guardadas para terminar depois"
TITULO = "O cadastro mudou"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def a_vista(r, texto):
    return [p for p in r.onde(texto) if 60 <= p[1] < r.altura() - 30]


def editar(r, de, para):
    """Clica no campo que mostra `de`, apaga tudo e digita `para`."""
    if not r.rolar_ate(de):
        return False
    x, y = a_vista(r, de)[0]
    r.clicar_em(x, y)
    time.sleep(0.5)
    xdo("key", "ctrl+a")
    xdo("key", "BackSpace")
    xdo("type", "--delay", "60", para)
    time.sleep(0.5)
    return True


def produto(pasta, peca):
    return nav.ler(pasta, "SELECT codigo_original, local, marca FROM produto WHERE id = ?", peca)[0]


def rascunhos_abertos(pasta):
    return nav.ler(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'peca' AND situacao = 'aberto'")[0][0]


def linhas(r, texto):
    """Um ponto por linha da tela com este texto, de cima para baixo: o botão aparece duas vezes na lista dos textos
    (o do botão e o do rótulo dentro dele, na mesma altura)."""
    pontos = []
    for p in sorted(r.onde(texto), key=lambda p: (p[1], p[0])):
        if not pontos or abs(p[1] - pontos[-1][1]) > 5:
            pontos.append(p)
    return pontos


def _alvo_da_escolha(tx, campo, botao):
    cartao = nav.base.geos_de(tx, "fundoDaJanelinha")
    nomes = [y for _, y, t in tx if t == campo]
    if not cartao or not nomes:
        return None
    cx, cy, cw, ch = cartao[-1]
    abaixo = sorted((y, x) for x, y, t in tx if t == botao and y > nomes[-1] and cx < x < cx + cw)
    if not abaixo:
        return None
    y, x = abaixo[0]
    visivel = cy < y < cy + ch and (0, 0, f"RECORTE:{x},{y}") not in tx
    # O botão e o texto têm o mesmo centro até a escolha pôr um visto à esquerda do texto.
    marcado = any(yy == y and xx > x + 2 for yy, xx in abaixo)
    return cartao[-1], x, y, visivel, marcado


def escolher(r, campo, botao):
    """Espera o cartão parar. Só confirma o clique se o visto aparecer na linha pedida."""
    anterior = None
    for _ in range(24):
        alvo = _alvo_da_escolha(r.textos_para_clicar(), campo, botao)
        if not alvo:
            return False
        if alvo != anterior:
            anterior = alvo
            time.sleep(0.15)
            continue
        (cx, cy, cw, ch), x, y, visivel, marcado = alvo
        if visivel:
            if marcado:
                return False
            r.clicar_em(x, y)
            for _ in range(12):
                novo = _alvo_da_escolha(r.textos_para_clicar(), campo, botao)
                if novo and novo[3] and novo[4]:
                    return True
                time.sleep(0.15)
            return False
        xdo("mousemove", str(round(cx + cw / 2)), str(round(cy + ch / 2)), "click", "5")
        anterior = None
        time.sleep(0.5)
    return False


def mudar_por_fora(pasta, peca, orig, local, marca):
    nav.por_fora(pasta, f"""
        UPDATE produto SET codigo_original = '{orig}', local = '{local}', marca = '{marca}',
               atualizado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+1 minute')
         WHERE id = '{peca}';""")


def guardado(placar, r, nome):
    """Logo depois da primeira mudança: no abismo o aviso passa sozinho, em 10 s (dono, 28/12, item 17). Ele abre o vão no
    meio da ficha e desce o resto dela: um clique no preto o fecha antes do próximo campo."""
    placar.ok(f"{nome}: guardado ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 10), r.foto("-guardado"))
    placar.ok(f"{nome}: um clique no preto fecha o aviso de guardado", r.fechar_temporario("Guardado às"), r.foto("-fechou"))


def anotar(placar, r, nome):
    ok = placar.ok
    def corretor_aberto():
        return any(t.startswith("GEO:balaoCorretor:") for _, _, t in r.textos())

    if corretor_aberto():
        xdo("key", "Escape")
        ok(f"{nome}: o primeiro Esc fecha só o corretor",
           r.esperar(lambda: not corretor_aberto() and not r.tem_igual("Anotar")
                     and r.tem("Pastilha de freio"), 6))
    xdo("key", "Escape")
    ok(f"{nome}: Esc abre a janelinha com Anotar", r.esperar(lambda: r.tem_igual("Anotar"), 6), r.foto("-janelinha"))
    r.clicar("Anotar")
    ok(f"{nome}: anotado", r.esperar(lambda: r.tem("Anotado nos Rascunhos"), 6), r.foto("-anotado"))


def roteiro(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081e-")
    try:
        nav.montar_loja(pasta)
        peca = nav.ler(pasta, "SELECT id FROM produto WHERE nome = 'Pastilha de freio'")[0][0]
        nav.por_fora(pasta, f"""
            UPDATE produto SET codigo_original = 'ORIG-1', local = 'PRAT-A', marca = 'MARCA-A' WHERE id = '{peca}';""")

        # 1. Anotar o rascunho com dois campos mudados.
        r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "t081e-1-anotar")
        try:
            r.entrar("Ana")
            ok("1. abriu a peça", r.esperar(lambda: r.tem("Pastilha de freio"), 15))
            time.sleep(1)
            ok("1. mudou o código original", editar(r, "ORIG-1", "ORIG-RASC"), r.foto("-orig"))
            guardado(placar, r, "1")
            ok("1. mudou o local", editar(r, "PRAT-A", "PRAT-RASC"), r.foto("-local"))
            time.sleep(1)  # a guarda da segunda mudança (0,6 s depois da última tecla)
            anotar(placar, r, "1")
        finally:
            r.fechar()
        mudar_por_fora(pasta, peca, "ORIG-CAD", "PRAT-CAD", "MARCA-CAD")
        ok("1. o cadastro mudou por fora", produto(pasta, peca) == ("ORIG-CAD", "PRAT-CAD", "MARCA-CAD"))

        # 2 e 3. Continuar: a janelinha, as escolhas e o salvar.
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081e-2-escolher")
        try:
            r.entrar("Ana")
            ok("2. a tela dos Rascunhos mostra a peça", r.esperar(lambda: r.tem(CABECALHO) and r.tem_igual("Continuar"), 10),
               r.foto("-rascunhos"))
            r.clicar("Continuar")
            abriu = r.esperar(lambda: r.tem_igual(TITULO), 10)
            ok("2. Continuar abre a janelinha 'O cadastro mudou'", abriu, r.foto("-janelinha"))
            ok("2. com os dois campos mudados nos dois lados",
               r.tem_igual("Código original") and r.tem_igual("Local") and r.tem_igual("ORIG-CAD")
               and r.tem_igual("ORIG-RASC") and r.tem_igual("PRAT-CAD") and r.tem_igual("PRAT-RASC"))
            ok("2. a marca (mudou só no cadastro) não é perguntada", not r.tem_igual("MARCA-A"))
            ok("2. sem o aviso vermelho de cadastro alterado", not r.tem("alterado depois que o rascunho"))
            ok("2. duas linhas de escolha", len(linhas(r, "Usar o anotado")) == 2 and len(linhas(r, "Ficar com o de agora")) == 2)
            r.clicar("Continuar")
            time.sleep(0.8)
            ok("2. 'Continuar' não anda sem as escolhas", r.tem_igual(TITULO), r.foto("-sem-escolha"))
            ok("2. escolheu o anotado no código original", escolher(r, "Código original", "Usar o anotado"), r.foto("-escolhido-1"))
            ok("2. escolheu o de agora no local", escolher(r, "Local", "Ficar com o de agora"), r.foto("-escolhido"))
            r.clicar("Continuar")
            ok("3. a janelinha fecha", r.esperar(lambda: not r.tem_igual(TITULO), 6), r.foto("-fechou"))
            time.sleep(0.8)
            ok("3. a ficha mostra o código anotado (ORIG-RASC)", r.rolar_ate("ORIG-RASC") and not r.onde("ORIG-CAD"),
               r.foto("-orig"))
            ok("3. a ficha mostra o local de agora (PRAT-CAD)", r.rolar_ate("PRAT-CAD") and not r.onde("PRAT-RASC"),
               r.foto("-local"))
            ok("3. a marca nova do cadastro ficou (MARCA-CAD)", r.rolar_ate("MARCA-CAD") and not r.onde("MARCA-A"),
               r.foto("-marca"))
            xdo("key", "F2")
            ok("3. salvou (F2)", r.esperar(lambda: r.tem("Alterações salvas"), 10), r.foto("-salvou"))
            ok(f"3. gravado: ORIG-RASC, PRAT-CAD e MARCA-CAD ({produto(pasta, peca)})",
               produto(pasta, peca) == ("ORIG-RASC", "PRAT-CAD", "MARCA-CAD"))
            ok("3. o rascunho foi concluído", rascunhos_abertos(pasta) == 0)
        finally:
            r.fechar()

        # 4. Esc na janelinha: volta sem mudar nada, e o rascunho fica.
        r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "t081e-3-anotar")
        try:
            r.entrar("Ana")
            ok("4. abriu a peça", r.esperar(lambda: r.tem("Pastilha de freio"), 15))
            time.sleep(1)
            ok("4. mudou o local", editar(r, "PRAT-CAD", "PRAT-OUTRO"))
            guardado(placar, r, "4")
            anotar(placar, r, "4")
        finally:
            r.fechar()
        mudar_por_fora(pasta, peca, "ORIG-RASC", "PRAT-LA", "MARCA-CAD")
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081e-4-desistir")
        try:
            r.entrar("Ana")
            ok("4. a tela dos Rascunhos mostra a peça", r.esperar(lambda: r.tem_igual("Continuar"), 10))
            r.clicar("Continuar")
            ok("4. a janelinha abre", r.esperar(lambda: r.tem_igual(TITULO), 10), r.foto("-janelinha"))
            xdo("key", "Escape")
            ok("4. Esc fecha e volta aos Rascunhos", r.esperar(lambda: not r.tem_igual(TITULO) and r.tem(CABECALHO), 8),
               r.foto("-voltou"))
            ok("4. a peça continua nos Rascunhos", r.tem_igual("Continuar"))
            ok(f"4. o cadastro não mudou ({produto(pasta, peca)})", produto(pasta, peca) == ("ORIG-RASC", "PRAT-LA", "MARCA-CAD"))
            ok("4. o rascunho continua aberto", rascunhos_abertos(pasta) == 1)
        finally:
            r.fechar()

        erros = []
        for caminho in placar.logs:
            if os.path.exists(caminho):
                with open(caminho, encoding="utf-8", errors="replace") as fl:
                    erros += [ln.strip() for ln in fl if "TypeError" in ln or "ReferenceError" in ln]
        ok("nenhum TypeError/ReferenceError no registro do Qt", not erros)
        for linha in erros[:10]:
            print("   ", linha)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(nav.PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({nav.PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081e-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    print("BINÁRIO:", nav.PROGRAMA, flush=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = nav.Placar()
    try:
        try:
            roteiro(placar, fotos)
        except Exception as e:
            placar.ok(f"o roteiro chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    print("fotos em", fotos)
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
