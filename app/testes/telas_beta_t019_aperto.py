#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T019; parecer 71, M-3, M-1 e B-1): desistir do pedido da senha do gerente enquanto ela
ainda está sendo conferida (o aperto em segundo plano).

Loja Beta criada pela tela (a Ana, gerente, com a conta de gerente da linha-raiz: a conferência leva uma derivação
de verdade). O aperto usado é o "Ligar o fiscal neste computador" (Configurações › Fiscal); nada sai do computador.
O Esc vai junto com o Enter (as duas teclas na mesma fila do X), então chega durante a conferência.

- A1: senha errada + Esc: a janelinha fecha, a tela continua no Fiscal, o resultado não aparece; a senha errada conta
  como tentativa (entrada_falha 'gerente' = 1) e fica na auditoria como "desistiu antes da resposta" (B-1).
- A2: fechar e reabrir: a janelinha abre limpa; senha certa + Esc: nada é gravado (o fiscal continua desligado, nenhum
  "gerente.aperto" nem "fiscal.ligar" na auditoria).
- A3: reabrir de novo, senha certa sem Esc: liga ("Ligado neste computador"); a desistência anterior não deixou nada
  preso (sem "Aguarde") e a contagem de erros zera.
- A4: outra tela: desligar, pedir de novo, senha errada + Esc + Esc (sai das Configurações): a tentativa conta e fica
  na auditoria do mesmo jeito; o programa continua aberto.
- A5: zero TypeError/ReferenceError e zero aviso de "anchors" em item de layout nos registros (M-1).
- A6 (parecer 73, N-1): a espera ("Conferindo a senha…") aparece com a janelinha ainda aberta, no computador, no
  celular (360 × 780) e numa janela baixa (800 × 480); uma foto de cada. Para a espera durar o bastante para a foto,
  o Rustinho fica num núcleo só, disputado por três laços (a derivação sem disputa leva menos que os 220 ms do
  esmaecer).
  A espera do aperto não tem o aviso de "minutos"; no computador tem a seta (o mesmo que o Esc), no celular não (como
  no Painel: lá é o voltar do aparelho).
- A7 (parecer 73, N-4), no computador: com a espera à vista, a seta dela fecha a janelinha sem gravar nada; depois, a
  senha certa liga. O "Aguarde" de quem pede de novo antes do fim da conferência fica no teste de QML telas_beta_t019_aguarde.py.

Uso: python3 telas_beta_t019_aperto.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem de
RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se aprovado.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":71")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_beta_t009 as t9  # noqa: E402  (a espera da linha-raiz)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)

u, tema = d.u, d.tema
TELA = u.TELA
PAINEL = "Ligar o fiscal neste computador"
DESISTIU = "%desistiu antes da resposta%"
AVISO_DO_LAYOUT = "Detected anchors on an item that is managed by a layout"


def contar(loja, sql, *p):
    return d.banco(loja, sql, *p)


def falhas(loja):
    return contar(loja, "SELECT COALESCE(MAX(quantidade), 0) FROM entrada_falha WHERE usuario_id = 'gerente'")


def desistencias(loja):
    return contar(loja, "SELECT COUNT(*) FROM auditoria WHERE acao = 'gerente.senha_errada' AND detalhes LIKE ?",
                  DESISTIU)


def registros(loja, acao):
    return contar(loja, "SELECT COUNT(*) FROM auditoria WHERE acao = ?", acao)


def clicar_visivel(rr, texto):
    """Clica no texto; se ele está abaixo da borda (celular, janela baixa), rola a tela até ele aparecer."""
    for _ in range(10):
        t = rr.textos()
        alvo = [(x, y) for x, y, tx in t if d.base.simples(tx) == d.base.simples(texto)]
        if not alvo:
            return False
        _, _, largura, altura = tema.janela_do_rustinho()
        # Nas Configurações, o título e as abas ficam fixos no alto e só o Fiscal, embaixo deles, rola: o que fica sob
        # o topo não recebe o clique. O topo acaba logo abaixo da última aba ("Sobre").
        abas = [y for _, y, tx in t if d.base.simples(tx) == "sobre"]
        de_cima = (max(abas) + 40) if abas else 0
        if de_cima <= alvo[0][1] <= altura - 30:
            return rr.clicar(texto)
        px, py = rr.ponto(largura // 2, altura - 80)
        d.base.xdo("mousemove", str(px), str(py), "click", "--repeat", "2", "5" if alvo[0][1] > altura - 30 else "4")
        time.sleep(0.5)
    return False


def abrir_o_pedido(rr):
    """Clica em "Ligar" e espera a janelinha; devolve os textos. No celular, toca no campo da senha (lá o teclado
    não abre sozinho: `Campo.podeFocar`), como a pessoa faria."""
    t = None
    # Duas tentativas: logo depois de redimensionar a janela (sem gerenciador de janelas), o primeiro clique às vezes se
    # perde (04/12, janela de 800 × 480: o "Ligar" à vista e a janelinha sem abrir; o mesmo clique depois abre).
    for _ in range(2):
        if not clicar_visivel(rr, "Ligar"):
            return None
        t = d.esperar(rr, lambda x: d.tem_texto(x, PAINEL), 8)
        if d.tem_texto(t, PAINEL):
            break
    if d.tem_texto(t, PAINEL):
        for x, y, tx in t:
            if d.base.simples(tx) == "senha do gerente":
                px, py = rr.ponto(x, y + 40)  # o campo fica logo abaixo do rótulo
                d.base.xdo("mousemove", str(px), str(py), "click", "1")
                time.sleep(0.3)
                break
    return t


def enviar(senha, *depois):
    """Digita a senha e manda o Enter e as teclas seguintes numa chamada só (a mesma fila de eventos)."""
    d.digitar(senha)
    d.base.xdo("key", "Return", *depois)


def esperar_conferencia():
    # A derivação leva menos de 2 s; o descarte vem logo depois, na fila do Qt.
    time.sleep(6)


class Disputado:
    """O Rustinho num núcleo só, com três laços disputando o mesmo núcleo: a conferência da senha dura uns segundos."""

    def __init__(self, pid, lacos=3):
        self.pid = str(pid)
        self.n = lacos

    def __enter__(self):
        subprocess.run(["taskset", "-a", "-p", "-c", "0", self.pid], capture_output=True, check=True)
        self.lacos = [subprocess.Popen(["taskset", "-c", "0", sys.executable, "-c", "while True: pass"])
                      for _ in range(self.n)]
        return self

    def __exit__(self, *_):
        for p in self.lacos:
            p.kill()
            p.wait()
        subprocess.run(["taskset", "-a", "-p", "-c", f"0-{os.cpu_count() - 1}", self.pid], capture_output=True)


ESPERA = "Conferindo a senha"


def seta_da_espera(t):
    """A seta da espera do aperto (nome acessível "Voltar"): a mais perto do título da espera. A seta da janelinha
    também está na lista, mas fica coberta pela espera."""
    titulo = next(((x, y) for x, y, tx in t if ESPERA.lower() in d.base.simples(tx)), None)
    setas = [(x, y) for x, y, tx in t if d.base.simples(tx) == "voltar"]
    if titulo is None or not setas:
        return None
    return min(setas, key=lambda p: (p[0] - titulo[0]) ** 2 + (p[1] - titulo[1]) ** 2)


def foto_da_espera(rr, nome, senha, com_seta=True):
    """Manda a senha com o Rustinho disputado e fotografa a espera; devolve se ela apareceu com a janelinha aberta."""
    # 15 laços: com 3, na janela baixa a conferência acabava entre a leitura dos textos e a foto.
    with Disputado(rr.p.pid, lacos=15):
        enviar(senha)
        t = d.esperar(rr, lambda x: d.tem_texto(x, ESPERA), 20)
        time.sleep(0.4)  # o esmaecer de 220 ms
        rr.foto(nome)
    # A espera do aperto não tem o aviso de "minutos" (parecer 73, N-2) e, no computador, tem a seta (o mesmo que o
    # Esc); no celular a seta some, como no Painel (lá é o voltar do aparelho). Numa janela baixa ela cobre a
    # janelinha inteira, inclusive o título.
    do_aperto = d.tem_texto(t, ESPERA) and not d.tem_texto(t, "Não feche o Rustinho")
    return do_aperto and (seta_da_espera(t) is not None or not com_seta)


def desligar(rr):
    if not clicar_visivel(rr, "Desligar"):
        return False
    d.esperar(rr, lambda x: d.tem_texto(x, "Desligar o fiscal neste computador?"), 10)
    d.base.xdo("key", "Return")
    t = d.esperar(rr, lambda x: d.tem_texto(x, "Desligado neste computador"), 15)
    return d.tem_texto(t, "Desligado neste computador")


def espera_em_outro_tamanho(rr, nome, com_seta=True):
    """Pede de novo, fotografa a espera com a senha certa e desliga outra vez; devolve se a espera apareceu."""
    t = abrir_o_pedido(rr)
    if t is None or not d.tem_texto(t, PAINEL):
        return False
    vista = foto_da_espera(rr, nome, d.base.SENHA["Ana"], com_seta)
    t = d.esperar(rr, lambda x: d.tem_texto(x, "Ligado neste computador"), 30)
    return vista and d.tem_texto(t, "Ligado neste computador") and desligar(rr)


def desistir_durante_a_conferencia(fotos, logs, conferir):
    loja = tempfile.mkdtemp(prefix="rustinho-t019-aperto-")
    rr = None
    try:
        d.preparar_loja_pela_tela(loja, fotos, logs)
        if not t9.esperar_raiz(loja, fotos, logs):
            conferir("A0", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            return
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, "t019_aperto")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Desligado neste computador"), 30)
        rr.foto("-0-fiscal")
        if not d.tem_texto(t, "Desligado neste computador"):
            conferir("A0", "o Fiscal abre desligado", False, f"veja {rr.saida}")
            return

        # A1: senha errada + Esc.
        t = abrir_o_pedido(rr)
        pediu = t is not None and d.tem_texto(t, PAINEL)
        if pediu:
            enviar("senha-errada-t019", "Escape")
        esperar_conferencia()
        t = rr.textos()
        rr.foto("-1-errada-desistida")
        fechou = not d.tem_texto(t, PAINEL)
        continua = d.tem_texto(t, "Desligado neste computador")
        sem_resultado = not d.tem_texto(t, "Senha do gerente errada")
        n_falhas, n_desist = falhas(loja), desistencias(loja)
        conferir("A1", "senha errada + Esc: fecha sem resultado na tela, e a tentativa conta",
                 pediu and fechou and continua and sem_resultado and n_falhas == 1 and n_desist == 1,
                 f"pediu {pediu}; fechou {fechou}; continua no Fiscal {continua}; sem o erro na tela {sem_resultado}; "
                 f"falhas {n_falhas}; desistências na auditoria {n_desist}")

        # A2: reabrir; senha certa + Esc: nada gravado.
        t = abrir_o_pedido(rr)
        reabriu = t is not None and d.tem_texto(t, PAINEL)
        limpo = reabriu and not d.tem_texto(t, "Senha do gerente errada")
        if reabriu:
            enviar(d.base.SENHA["Ana"], "Escape")
        esperar_conferencia()
        t = rr.textos()
        rr.foto("-2-certa-desistida")
        fechou = not d.tem_texto(t, PAINEL)
        desligado = d.tem_texto(t, "Desligado neste computador")
        apertos, ligou = registros(loja, "gerente.aperto"), registros(loja, "fiscal.ligar")
        conferir("A2", "reabre limpa; senha certa + Esc: nada gravado",
                 reabriu and limpo and fechou and desligado and apertos == 0 and ligou == 0,
                 f"reabriu {reabriu}; limpa {limpo}; fechou {fechou}; continua desligado {desligado}; "
                 f"gerente.aperto {apertos}; fiscal.ligar {ligou}")

        # A3: reabrir; senha certa sem Esc: liga.
        t = abrir_o_pedido(rr)
        reabriu = t is not None and d.tem_texto(t, PAINEL)
        espera_no_computador = False
        if reabriu:
            # A espera dentro do painel (M-1; parecer 73, N-1).
            espera_no_computador = foto_da_espera(rr, "-3a-conferindo", d.base.SENHA["Ana"])
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Ligado neste computador"), 30)
        rr.foto("-3b-ligado")
        ligado = d.tem_texto(t, "Ligado neste computador")
        aguarde = d.tem_texto(t, "Aguarde")
        conferir("A3", "reabre e, com a senha certa, liga (nada preso da desistência)",
                 reabriu and ligado and not aguarde and falhas(loja) == 0 and registros(loja, "fiscal.ligar") == 1,
                 f"reabriu {reabriu}; ligado {ligado}; aguarde {aguarde}; falhas {falhas(loja)}; "
                 f"fiscal.ligar {registros(loja, 'fiscal.ligar')}")

        # A4: desligar; pedir de novo; senha errada + Esc + Esc (sai da tela).
        desligou = desligar(rr)
        t = abrir_o_pedido(rr) if desligou else None
        pediu = t is not None and d.tem_texto(t, PAINEL)
        if pediu:
            enviar("outra-errada-t019", "Escape", "Escape")
        esperar_conferencia()
        t = rr.textos()
        rr.foto("-4-outra-tela")
        vivo = rr.p.poll() is None
        saiu = not d.tem_texto(t, PAINEL) and not d.tem_texto(t, "Senha do gerente errada")
        # Parecer 73, N-4: o segundo Esc levou ao Início de fato (o "F11" só existe lá; o fiscal não está mais à vista).
        no_inicio = d.tem_texto(t, "F11") and not d.tem_texto(t, "Desligado neste computador")
        n_falhas, n_desist = falhas(loja), desistencias(loja)
        conferir("A4", "senha errada + Esc + Esc (outra tela): a tentativa conta do mesmo jeito",
                 desligou and pediu and vivo and saiu and no_inicio and n_falhas == 1 and n_desist == 2,
                 f"desligou {desligou}; pediu {pediu}; programa aberto {vivo}; sem a janelinha nem o erro {saiu}; "
                 f"no Início {no_inicio}; "
                 f"falhas {n_falhas}; desistências na auditoria {n_desist}")

        # A6: a espera no celular e numa janela baixa (o computador já foi no A3).
        rr.fechar()
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, "t019_aperto_celular", celular=True)
        logs.append(rr.saida)
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Desligado neste computador"), 30)
        rr.foto("-6-celular-fiscal")
        no_celular = espera_em_outro_tamanho(rr, "-6a-conferindo-celular", com_seta=False)
        rr.redimensionar(800, 480)
        time.sleep(1)
        na_janela_baixa = espera_em_outro_tamanho(rr, "-6b-conferindo-janela-baixa", com_seta=False)
        conferir("A6", "a espera aparece com a janelinha aberta: computador, celular e janela baixa",
                 espera_no_computador and no_celular and na_janela_baixa,
                 f"computador {espera_no_computador}; celular {no_celular}; janela baixa {na_janela_baixa} "
                 f"(fotos -3a, -6a e -6b)")

        # A7 (parecer 73, N-4): o Voltar da espera fecha a janelinha sem gravar nada; depois, a senha certa liga.
        # O "Aguarde" de quem pede de novo antes do fim da conferência é conferido no teste de QML
        # telas_beta_t019_aguarde.py (aqui, com o Rustinho disputado, os toques do pedido novo se perdiam no Xvfb).
        # A seta da espera só existe no computador: o A7 abre o programa de novo sem o --celular.
        rr.fechar()
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, "t019_aperto_seta")
        logs.append(rr.saida)
        rr.entrar("Ana")
        d.esperar(rr, lambda x: d.tem_texto(x, "Desligado neste computador"), 30)
        antes_ligar = registros(loja, "fiscal.ligar")
        t = abrir_o_pedido(rr)
        pediu = t is not None and d.tem_texto(t, PAINEL)
        na_espera = False
        if pediu:
            with Disputado(rr.p.pid, lacos=31):
                enviar(d.base.SENHA["Ana"])
                t = d.esperar(rr, lambda x: d.tem_texto(x, ESPERA), 20)
                volta = seta_da_espera(t)
                na_espera = d.tem_texto(t, ESPERA) and volta is not None
                if na_espera:
                    px, py = rr.ponto(*volta)
                    d.base.xdo("mousemove", str(px), str(py), "click", "1")
                    time.sleep(1)
        esperar_conferencia()
        t = rr.textos()
        rr.foto("-7-voltou")
        voltou = not d.tem_texto(t, PAINEL) and not d.tem_texto(t, ESPERA)
        nada = registros(loja, "fiscal.ligar") == antes_ligar and d.tem_texto(t, "Desligado neste computador")
        t = abrir_o_pedido(rr)
        ligou = False
        if t is not None and d.tem_texto(t, PAINEL):
            enviar(d.base.SENHA["Ana"])
            t = d.esperar(rr, lambda x: d.tem_texto(x, "Ligado neste computador"), 30)
            ligou = d.tem_texto(t, "Ligado neste computador") and registros(loja, "fiscal.ligar") == antes_ligar + 1
        rr.foto("-7-ligado")
        conferir("A7", "Voltar na espera: fecha sem gravar nada; depois a senha certa liga",
                 pediu and na_espera and voltou and nada and ligou,
                 f"pediu {pediu}; espera com Voltar {na_espera}; fechou {voltou}; nada gravado {nada}; ligou {ligou}")
    finally:
        if rr:
            rr.fechar()
        shutil.rmtree(loja, ignore_errors=True)


def avisos_do_layout(caminho):
    with open(caminho, encoding="utf-8", errors="replace") as f:
        return [ln.strip() for ln in f if AVISO_DO_LAYOUT in ln]


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t019-aperto-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1920x1080x24"], stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            desistir_durante_a_conferencia(fotos, logs, conferir)
        except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue para o fim)
            conferir("A0", "o roteiro chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        layout = [a for caminho in logs for a in avisos_do_layout(caminho)]
        conferir("A5", f"zero TypeError/ReferenceError e zero aviso de anchors em layout em {len(logs)} registros",
                 not erros and not layout, "; ".join((erros + layout)[:5]))
    finally:
        xvfb.terminate()
        xvfb.wait()

    reprovado = False
    for codigo in sorted(resultados):
        certo, nome, detalhe = resultados[codigo]
        print(f"  {'✔' if certo else '✘'} {codigo} {nome}" + ("" if certo else f" — {detalhe}"))
        if certo:
            print(f"      {detalhe}")
        reprovado |= not certo
    certas = sum(1 for c in resultados.values() if c[0])
    print(f"\nRESULTADO: {certas} de {len(resultados)} conferências certas; fotos em {fotos}")
    sys.exit(1 if reprovado or len(resultados) != 7 else 0)


if __name__ == "__main__":
    main()
