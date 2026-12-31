#!/usr/bin/env python3
"""QT-1b (dev.3.3): o S1 e o S2 pela tela, com o Rustinho de verdade numa tela virtual (Xvfb), sem Wayland. Tirado do
roteiro da 2ª re-revisão independente (Fable, 16/11/2026; `revisao_independente/fable/RELATORIO_REREVISAO2_QT1.md`,
OT-09: um roteiro que grave pela tela e mate o processo). Cada linha afirma o comportamento CERTO.

  A. Gravação pelo `Api.gravar` (TelaPessoa, `pessoa_salvar`): depois do quadro, a operação fica ENTREGUE no banco.
     Morte do processo (SIGKILL); ao reabrir, não há o aviso que pede para conferir, e o do S2, que só informa, aparece
     no abismo (0.9.20) com a hora em que o Rustinho fechou. O clique nele vale para sempre (T-04).
  B. Gravação pelo `janela.chamarGerente` (TelaPeca, `produto_salvar`): depois do quadro fica ENTREGUE; morte do
     processo; ao reabrir, a peça salva e vista na tela NÃO vira aviso para conferir (T-01). O do S2 passa sozinho, sem
     clique nenhum, e não volta.
  (A sonda do Qt da parte C do revisor, que não é o Rustinho, ficou só no relatório dele.)

    RUSTINHO_TELA=:88 python3 app/testes/telas_qt1_rerevisao2.py [pasta das fotos]
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_navegacao_casos as casos  # noqa: E402
from telas_navegacao_casos import PROGRAMA, TELA, Placar, ler, montar_loja, xdo  # noqa: E402
from telas_d09 import pilula_com, pilula_no_vao, pilulas_do_vao, vao_da_tela  # noqa: E402
import tela_virtual  # noqa: E402

PARA_CONFERIR = "O Rustinho fechou no meio do trabalho"
S2 = "O Rustinho fechou de repente às"


def morrer(r):
    """Como a morte do processo: SIGKILL, sem nenhum encerramento."""
    r.p.kill()
    r.p.wait(10)
    r.log.close()


def feitas(pasta, comando):
    """As operações deste comando gravadas na abertura que está correndo (a da tela)."""
    return ler(pasta, "SELECT comando, entregue, abertura FROM operacao_feita WHERE comando = ? "
                      "AND abertura = (SELECT MAX(numero) FROM programa_abertura) ORDER BY feita_ms", comando)


def dispensados(pasta):
    """Os avisos de queda que a Ana já viu neste computador."""
    return [a for a, in ler(pasta, "SELECT d.aviso FROM aviso_dispensado d JOIN usuario u ON u.id = d.usuario_id "
                                   "WHERE u.nome = 'Ana' AND d.aviso LIKE 'queda_sem_pendencia.%' ORDER BY d.aviso")]


def horas_agora():
    """A hora de agora e a do minuto anterior, como a frase as escreve."""
    return {time.strftime("%H:%M", time.localtime(time.time() - s)) for s in (0, 60)}


def fechou_de_repente(r):
    """Espera o aviso do S2 no vão. Ele passa sozinho em 5 segundos com ele à vista: quem chama age logo."""
    xdo("mousemove", "3", "3")
    return r.esperar_vao(lambda t: pilula_no_vao(t, S2) == "", 8)


def parte_a(placar, fotos, pasta):
    ok = placar.ok
    ze = ler(pasta, "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'")[0][0]
    r = placar.abrir(pasta, "TelaPessoa", {"pessoaId": ze}, fotos, "a1-pessoa")
    try:
        r.entrar("Ana")
        pos = [(x, y) for x, y, t in r.textos() if t == "Zé da Oficina"]
        if not pos:
            raise RuntimeError(f"não achei o campo do nome (veja {r.saida})")
        r.clicar_em(*pos[-1])
        xdo("key", "End")
        xdo("type", "--delay", "60", " X")
        time.sleep(0.6)
        xdo("key", "F2")
        salvo = r.esperar(lambda: r.tem("Alterações salvas"), 6)
        f = r.foto("-1")
        time.sleep(2)
        l = feitas(pasta, "pessoa_salvar")
        print(f"QT1-RR2 A: operacao_feita (comando, entregue, abertura) = {l}", flush=True)
        ok("A1: pessoa_salvar pela tela (Api.gravar) foi gravada", salvo and len(l) == 1, f)
        ok("A2: depois do quadro, ela está ENTREGUE no banco (S1)", len(l) == 1 and l[0][1] == 1, f)
        fechou_as = horas_agora()
    finally:
        morrer(r)
    r = placar.abrir(pasta, "TelaInicio", {}, fotos, "a2-inicio")
    try:
        r.entrar("Ana")
        t = fechou_de_repente(r)
        p, errado = pilula_com(t, S2), pilula_no_vao(t, S2)
        clicou = r.clicar_na_pilula(S2, "frase")
        depois = r.esperar_vao(lambda x: pilula_com(x, S2) is None)
        f = r.foto("-2")
        ok("A4: aparece o aviso do S2, inteiro no vão, e ele só informa (sem botão)",
           errado == "" and p["botao"] is None and p["outro"] is None, f"{f} {errado} {p}")
        ok("A3: depois da queda, sem o aviso para conferir (a tela tinha mostrado a gravação)",
           pilula_com(t, PARA_CONFERIR) is None and pilula_com(depois, PARA_CONFERIR) is None, f)
        frase = p["frase"] if p else ""
        print(f"QT1-RR2 A: a frase do S2 = {frase!r}, com o programa morto às {sorted(fechou_as)}", flush=True)
        # A OT-02 da 2ª re-revisão do QT-1 (a hora não aparecia na linha) acabou na 0.9.20: a frase traz a hora.
        ok("A5: a frase diz a hora em que o Rustinho fechou, e o que ficou guardado",
           any(f"às {h}." in frase for h in fechou_as) and "guardado, menos senhas" in frase, frase)
        # T-04: o clique é de quem clicou (por pessoa), e não uma marca do computador.
        visto = dispensados(pasta)
        marca = ler(pasta, "SELECT chave, valor FROM config WHERE chave LIKE 'aviso_escondido.queda%'")
        ok(f"A6: o clique tira o aviso do S2 e vale para a Ana ({visto})",
           clicou and pilula_com(depois, S2) is None and len(visto) == 1 and not marca, f)
        time.sleep(24)  # o Início confere os avisos de novo a cada 20 s
        voltou = pilula_com(r.esperar_vao(), S2) is not None
        ok("A7: 24 s depois (o Início leu os avisos de novo), ele continua fora", not voltou, r.foto("-4-depois-de-24s"))
        # A mesma pessoa sai e entra de novo, no mesmo dia, sem queda nova (A8 e A9). D-AUD-3 mudou em
        # 25/11/2026 (regra 1): o "Sair" fica na tela de Usuários. Este roteiro não passa por lá; A8 e A9
        # continuam fora dele.
        placar.nao_se_aplica("A8 e A9", "o sair da conta fica na tela de Usuários (D-AUD-3, 25/11/2026); fora deste roteiro")
    finally:
        morrer(r)


def parte_b(placar, fotos, pasta):
    ok = placar.ok
    filtro = ler(pasta, "SELECT id FROM produto WHERE nome = 'Filtro de óleo'")[0][0]
    r = placar.abrir(pasta, "TelaPeca", {"produtoId": filtro}, fotos, "b1-peca")
    try:
        r.entrar("Ana")
        if not r.clicar("100,00"):
            raise RuntimeError(f"não achei o preço de revenda (veja {r.saida})")
        xdo("key", "ctrl+a")
        xdo("type", "--delay", "60", "120")
        time.sleep(0.5)
        xdo("key", "F2")
        salvo = r.esperar(lambda: r.tem("Alterações salvas"), 6)
        f = r.foto("-1")
        # Mais quadros desenhados: o aviso verde some, o ponteiro passa por cima dos botões.
        for i in range(8):
            xdo("mousemove", str(300 + 60 * i), str(200 + 30 * i))
            time.sleep(0.5)
        l = feitas(pasta, "produto_salvar")
        print(f"QT1-RR2 B: operacao_feita (comando, entregue, abertura) = {l}", flush=True)
        ok("B1: produto_salvar pela tela (chamarGerente) foi gravada", salvo and len(l) == 1, f)
        ok("B2: depois do quadro (e de 4 s de tela desenhada), ela está ENTREGUE no banco (S1)",
           len(l) == 1 and l[0][1] == 1, f)
    finally:
        morrer(r)
    r = placar.abrir(pasta, "TelaInicio", {}, fotos, "b2-inicio")
    try:
        r.entrar("Ana")
        t = fechou_de_repente(r)
        desde = time.monotonic()
        f = r.foto("-1")
        ok("B3: a peça salva e mostrada na tela NÃO vira aviso para conferir depois da queda",
           pilula_no_vao(t, S2) == "" and pilula_com(t, PARA_CONFERIR) is None, f"{f} {pilula_no_vao(t, S2)}")
        # Outra queda é outra ocorrência: a dispensa da parte A não vale para ela. Sem clique, o aviso passa em 5 segundos.
        # O vão só fecha se era o último: nesta loja fica "Faltam dados da loja…", que tem botão e espera o clique.
        t = r.esperar_vao(lambda x: pilula_com(x, S2) is None, 10)
        durou = time.monotonic() - desde
        outros = [p["frase"] for p in pilulas_do_vao(t)]
        ok(f"B4: sem clique, o aviso do S2 passa sozinho e o vão fica só com os outros ({durou:.1f} s; {outros})",
           pilula_com(t, S2) is None and 2 < durou < 9
           and (vao_da_tela(t)["altura"] > 0) == bool(outros), r.foto("-2"))
        visto = dispensados(pasta)
        time.sleep(24)
        t = r.esperar_vao()
        ok(f"B5: e não volta ({visto})", len(visto) == 2 and pilula_com(t, S2) is None
           and [p["frase"] for p in pilulas_do_vao(t)] == outros, r.foto("-3"))
    finally:
        morrer(r)


def roteiro(placar, fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-qt1rr2-")
    try:
        montar_loja(pasta)
        parte_a(placar, fotos, pasta)
        parte_b(placar, fotos, pasta)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    aceitas = [":88", ":89", ":91", ":92", ":93"] + [f":{n}" for n in range(60, 75)]
    if TELA not in aceitas:
        sys.exit(f"use RUSTINHO_TELA=:88, :89, :91 a :93 ou :60 a :74 (pedida: {TELA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-qt1rr2-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    try:
        try:
            roteiro(placar, fotos)
        except Exception as e:  # parou no meio: conta como falha
            placar.ok(f"o roteiro chegou ao fim ({e})", False)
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
    print("fotos em", fotos)
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    casos.TELA = TELA
    main()
