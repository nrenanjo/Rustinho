"""DIN-21 no programa de desktop. Exige executor isolado e usa uma loja nova e sintética."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import telas_receber_altura as altura
import tela_virtual

nav = altura.nav


def executar():
    loja = tempfile.mkdtemp(prefix="din21-loja-")
    fotos = tempfile.mkdtemp(prefix="din21-tela-")
    print("Capturas em", fotos, flush=True)
    nav.montar_loja(loja)
    cliente = nav.ler(loja, "SELECT id FROM pessoa WHERE nome='Zé da Oficina'")[0][0]
    sql = "SELECT SUM(valor-pago) FROM conta_receber_saldo WHERE cliente_id=? AND cancelado_em IS NULL"
    saldo = nav.ler(loja, sql, cliente)[0][0]
    assert 0 < saldo < 20000, saldo
    nav.por_fora(loja, altura.conta("din21", "Teste", 20000 - saldo))
    assert nav.ler(loja,sql,cliente)[0][0] == 20000
    r = altura.Rustinho(loja, {"clienteInicial": cliente}, fotos, "receber", False, (1280, 760))

    def aguardar(texto):
        assert r.esperar(lambda: r.tem(texto), 10), texto

    def digitar(texto):
        nav.xdo("key", "ctrl+a")
        nav.xdo("type", "--delay", "100", texto)

    try:
        r.entrar("Ana")
        aguardar("Receber tudo")
        if r.tem("•••"):
            ponto = next((x, y) for x, y, t in r.textos() if t.startswith("GEO:olho:"))
            r.clicar_em(*ponto)
            time.sleep(0.4)
        assert r.clicar("Receber tudo")
        aguardar("Receber de")
        time.sleep(0.6)
        digitar("90")
        aguardar("Continua devendo R$ 110,00")
        # O aviso de rascunho move a janela. Confira o foco antes de substituir o valor digitado.
        def focar_desconto():
            r.clicar("R$ ou %")
            tela = r.textos()
            return any(t == "Desconto" and (x, y, "TESTE_ROTULO_COM_FOCO") in tela for x, y, t in tela)

        assert r.esperar(focar_desconto, 10), "o campo Desconto não recebeu o foco"
        digitar("10%")
        aguardar("Escolha sobre qual valor")
        assert r.clicar("Sobre a parte quitada")
        aguardar("Continua devendo R$ 100,00")
        aguardar("Desconto de R$ 10,00")
        r.foto("-parte")
        assert r.clicar("Sobre o saldo")
        aguardar("Continua devendo R$ 90,00")
        aguardar("Desconto de R$ 20,00")
        r.foto("-saldo")
        assert nav.ler(loja,sql,cliente)[0][0] == 20000
        # "Receber" também é a aba no alto da página. Usar o botão do painel.
        r.clicar_em(*max(r.onde("Receber"), key=lambda xy: xy[1]))
        assert r.esperar(lambda: nav.ler(loja,sql,cliente)[0][0] == 9000, 10), "a baixa divergiu"
        r.foto("-confirmado")
        print("DIN-21. Duas bases, prévia sem baixa e confirmação de saldo conferidas.")
    except Exception:
        r.foto("-falha")
        raise
    finally:
        r.fechar()


if __name__ == "__main__":
    if nav.CELULAR:
        sys.exit("Use o ambiente isolado de desktop da 016.")
    # A própria prova isola a casa e as preferências, inclusive nos executores do GitHub.
    casa = tempfile.mkdtemp(prefix="din21-casa-")
    os.environ.update(HOME=casa, XDG_CONFIG_HOME=casa + "/.config", XDG_DATA_HOME=casa + "/.local/share",
                      XDG_CACHE_HOME=casa + "/.cache", XDG_RUNTIME_DIR=casa)
    os.environ.pop("DBUS_SESSION_BUS_ADDRESS", None)
    if subprocess.run(["xdpyinfo", "-display", nav.TELA], capture_output=True).returncode == 0:
        sys.exit("A tela de teste já está em uso.")
    servidor = subprocess.Popen(tela_virtual.xvfb(nav.TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    try:
        time.sleep(1)
        assert servidor.poll() is None
        executar()
    finally:
        servidor.terminate()
        servidor.wait(timeout=10)
