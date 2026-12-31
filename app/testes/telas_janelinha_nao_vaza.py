#!/usr/bin/env python3
"""T035 da 005 (M-1 da R13): o clique do mouse numa linha tocável DENTRO de uma janelinha não atravessa para a linha da
tela de trás (no toque do celular, nem antes vazava).

Caso real: Estoque › Encomendas com três encomendas; "Nova encomenda"; no campo Cliente, a busca lista os clientes
(linhas com TapHandler) por cima da lista de encomendas (linhas com TapHandler que abrem a ficha da encomenda
com o botão "Cancelar encomenda"). Antes da T035, o clique no cliente também escolhia a encomenda que estava atrás.

O abismo (0.9.20; dono, 29 e 30/12/2026): a janelinha abre no vão, e a tela em volta se afasta. Mas a tela não se refaz: por
dentro, atrás da janelinha continuam as linhas que já estavam ali. É nelas que um clique que atravessasse cairia, e não no que
a pessoa vê em volta. Por isso o roteiro enche a lista até o pé da janela e guarda o lugar de cada linha antes de abrir.

Conferências:
- CONTROLE do sensor (B-4 da R14): a ficha abre na encomenda escolhida e a marca lateral da lista fica nela ao voltar;
- CONTROLE da sobreposição: por dentro, a linha do cliente fica na altura (e no x) de uma linha de encomenda, que não é a
  escolhida; sem isso, o roteiro reprova como "não medido" (ele não pode passar sem provar nada; B-1 da R13);
- a janelinha abre no vão, inteira, com a seta no canto dele;
- o clique no cliente escolhe o cliente (a linha da lista some; o nome vai para o campo);
- a escolha da lista de trás não muda nem abre outra ficha;
- CONTROLE do ponto: fechada a janelinha, o clique nesse mesmo lugar escolhe a encomenda que estava atrás.

    python3 app/testes/telas_janelinha_nao_vaza.py [pasta das fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_d09 import geos_de, janelinha_no_vao, vao_da_tela  # noqa: E402
from telas_navegacao_casos import Placar, montar_loja, por_fora, xdo, TELA  # noqa: E402
import tela_virtual  # noqa: E402

TITULOS = ("Pastilha dianteira", "Correia dentada", "Bomba de óleo")
# As que enchem a lista até o pé da janela, mais antigas que as três.
OUTRAS = tuple(f"Rolamento de prova {i:02d}" for i in range(1, 13))
# A encomenda escolhida antes de abrir a janelinha (o controle do sensor): uma que NÃO fica atrás da linha do cliente.
# A 1ª linha fica acima do cliente que vamos escolher.
ESCOLHIDA = "Bomba de óleo"


def escolhidos(r, ficha=False):
    """A ficha informa a peça. Na lista, a marca lateral acompanha a linha mesmo com o vão aberto."""
    xdo("mousemove", "1400", "950")
    time.sleep(0.6)
    tx = r.esperar_vao()
    if ficha:
        if not geos_de(tx, "detalheDaEncomenda") or not any(t == "Cancelar encomenda" for _, _, t in tx):
            return []
        return [nome for nome in TITULOS + OUTRAS if any(t.startswith(nome + " ") for _, _, t in tx)]
    if geos_de(tx, "detalheDaEncomenda"):
        return []
    return [s for _, y, s in tx if s in TITULOS + OUTRAS
            for _, topo, _, h in geos_de(tx, "traveDaLista") if topo <= y < topo + h]


def linha_do_cliente(r, nome):
    """A linha do cliente na lista da janelinha ("Nome" ou "Nome  ·  telefone"), e não a linha de uma encomenda atrás
    ("Nº 1 (Caixa 1) · Nome · …")."""
    return [(x, y) for x, y, t in r.textos() if t == nome or t.startswith(nome + "  ·")]


def caso(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-janelinha-vaza-")
    try:
        montar_loja(pasta, avisos=True)
        # Mais duas encomendas (a mesma receita da s6 do telas_c8_rerevisao2), e as que enchem a lista até embaixo.
        enchem = "".join(f"UPDATE o2 SET id = 'enc-p{i}', cliente_nome = 'Cliente {i}', descricao = '{t}', "
                         f"criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-{i} days'); "
                         "INSERT INTO encomenda SELECT * FROM o2; " for i, t in enumerate(OUTRAS, 1))
        por_fora(pasta,
                 # No vão sob o cabeçalho, o primeiro resultado cai sobre a busca de encomendas. O quinto já cai na lista.
                 "WITH numeros(i) AS (VALUES (1),(2),(3),(4)) "
                 "INSERT INTO pessoa (id, codigo, cliente, nome, busca, criado_em, atualizado_em, dispositivo) "
                 "SELECT 't035-' || i, 'T035-' || i, 1, 'Oficina de prova ' || i, 'oficina de prova ' || i, "
                 "datetime('now'), datetime('now'), 'teste-t035' FROM numeros; "
                 "CREATE TEMP TABLE o2 AS SELECT * FROM encomenda WHERE situacao = 'aberta' LIMIT 1; "
                 "UPDATE o2 SET id = 'enc-v2', cliente_nome = 'Cliente Dois', descricao = 'Correia dentada'; "
                 "INSERT INTO encomenda SELECT * FROM o2; "
                 "UPDATE o2 SET id = 'enc-v3', cliente_nome = 'Cliente Tres', descricao = 'Bomba de óleo', "
                 "criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+1 minute'); "
                 "INSERT INTO encomenda SELECT * FROM o2; " + enchem)
        r = placar.abrir(pasta, "TelaEstoque", {"secao": "encomendas"}, fotos, "vaza")
        try:
            r.entrar("Ana")
            s_ = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                                env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            for janela in s_.stdout.split():
                subprocess.run(["xdotool", "windowsize", janela, "1280", "1080"],
                               env=dict(os.environ, DISPLAY=TELA), check=True)
            time.sleep(1.5)
            if not ok("as encomendas aparecem", r.esperar(lambda: all(r.tem(t) for t in TITULOS), 15), r.foto("-1")):
                return
            # O lugar de cada linha na tela, com o vão fechado: abrir a janelinha não o muda.
            tx = r.esperar_vao(lambda t: vao_da_tela(t)["altura"] == 0, 15)
            linhas = [(t, y) for x, y, t in tx if t in TITULOS + OUTRAS]
            if not ok("CONTROLE: as linhas vão até o pé da janela, com o vão fechado",
                      vao_da_tela(tx)["altura"] == 0 and max(y for _, y in linhas) > vao_da_tela(tx)["janela"] - 90,
                      f"{r.foto('-1a')} {linhas}"):
                return
            # B-4 da R14: o controle positivo do sensor. Antes de abrir a janelinha, escolhe com o mouse uma encomenda que
            # NÃO fica atrás do clique (a ESCOLHIDA, "Bomba de óleo") e confere que o sensor a vê; depois, exige o
            # mesmo resultado (se vazar, abre a ficha da linha de trás).
            escolhida = [(x, y) for x, y, t in r.textos() if t == ESCOLHIDA]
            if escolhida:
                r.clicar_em(*escolhida[0])
                time.sleep(0.8)
            if not ok("CONTROLE: a ficha mostra a encomenda escolhida e a ação de cancelar",
                      bool(escolhida) and escolhidos(r, ficha=True) == [ESCOLHIDA], r.foto("-1b")):
                return
            xdo("key", "Escape")
            antes = escolhidos(r)
            if not ok("CONTROLE: a lista marca somente a encomenda escolhida", antes == [ESCOLHIDA],
                      f"{r.foto('-1c')} {antes}"):
                return
            r.clicar("Nova encomenda")
            if not ok("a janelinha da nova encomenda abre", r.esperar(lambda: r.tem("Para o cliente que paga"), 10),
                      r.foto("-2")):
                return
            errado = janelinha_no_vao(r.esperar_vao(lambda t: janelinha_no_vao(t) == ""))
            ok("a janelinha abre no vão, com a seta no canto dele", not errado, f"{r.foto('-2')} {errado}")
            # O cliente da loja de teste (comum::povoar): "Zé da Oficina".
            r.digitar("Oficina")
            achou = r.esperar(lambda: bool(linha_do_cliente(r, "Zé da Oficina")), 10)
            f = r.foto("-3")
            if not ok("a busca lista o cliente na janelinha", achou, f):
                return
            vao = vao_da_tela(r.esperar_vao())
            cliente = linha_do_cliente(r, "Zé da Oficina")[-1]
            # A trave dá a altura real da linha. O nome fica centrado nela.
            x, _, largura, _ = geos_de(tx, "listaDoEstoque")[0]
            h = geos_de(tx, "traveDaLista")[0][3]
            atras = [t for t, y in linhas if t != ESCOLHIDA and abs(y - cliente[1]) < h / 2 and x < cliente[0] < x + largura]
            print(f"MEDIDA: cliente em {cliente}; linhas de trás na mesma altura: {atras}", flush=True)
            if not ok("CONTROLE: há uma linha de encomenda atrás da linha do cliente (senão, não mede nada)",
                      len(atras) == 1 and vao["corte"] <= cliente[1] <= vao["corte"] + vao["altura"], f):
                return
            r.clicar_em(*cliente)
            time.sleep(1.2)
            f = r.foto("-4")
            # escolherCliente põe o nome no campo e esvazia a lista (a linha "Zé da Oficina  ·  …" some).
            # B-6 da R16: as duas partes são medidas: a linha da lista some, e o nome aparece no campo Cliente (acima dela).
            ok("o clique escolhe o cliente (a linha da lista some)",
               not any(abs(y - cliente[1]) < 6 for _, y in linha_do_cliente(r, "Zé da Oficina")), f)
            ok("o clique escolhe o cliente (o nome vai para o campo Cliente)",
               any(t == "Zé da Oficina" and y < cliente[1] - 6 for _, y, t in r.textos()), f)
            depois = escolhidos(r)
            print(f"MEDIDA: seleção antes {antes}, depois {depois}", flush=True)
            ok("o clique na janelinha não escolhe a encomenda de trás",
               depois == antes, f"{f} {depois}")
            # Um clique que tivesse atravessado teria mudado a escolha: fechada a janelinha, o mesmo ponto escolhe a de trás.
            xdo("key", "Escape")
            time.sleep(1)
            if r.tem_igual("Descartar"):
                r.clicar("Descartar")
            # Ao chegar à altura zero o clique ainda pode ser descartado (N6).
            t = r.esperar_vao(lambda t: vao_da_tela(t)["altura"] == 0 and (0, 0, "TESTE_CLIQUE_DESCARTADO:0") in t)
            if not ok("CONTROLE: a lista voltou ao mesmo lugar e já recebe cliques",
                      vao_da_tela(t)["altura"] == 0 and (0, 0, "TESTE_CLIQUE_DESCARTADO:0") in t
                      and [(s, y) for _, y, s in t if s in TITULOS + OUTRAS] == linhas and escolhidos(r) == antes):
                return
            r.clicar_em(*cliente)
            time.sleep(0.8)
            alvo = escolhidos(r, ficha=True)
            ok("CONTROLE: sem a janelinha, o clique no mesmo ponto escolhe a encomenda de trás", alvo == atras,
               f"{r.foto('-5')} {alvo} {atras}")
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-vaza-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    try:
        try:
            caso(placar, fotos)
        except Exception as e:
            placar.ok(f"chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
