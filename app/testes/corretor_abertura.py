"""MOR-08. No Linux, observar a carga em segundo plano sem digitar nada."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest


@unittest.skipUnless(sys.platform.startswith("linux"), "usa os nomes das linhas em /proc")
class Abertura(unittest.TestCase):
    def test_mor08_corretor_antes_da_primeira_tecla(self):
        programa = Path(os.environ["CARGO_TARGET_DIR"]) / "debug" / "rustinho"
        pasta = tempfile.mkdtemp(prefix="corretor-abertura-")
        ambiente = dict(os.environ, HOME=pasta, RUSTINHO_DADOS=pasta + "/banco", XDG_DATA_HOME=pasta + "/dados",
                        XDG_CONFIG_HOME=pasta + "/config", XDG_CACHE_HOME=pasta + "/cache",
                        XDG_RUNTIME_DIR=pasta, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software")
        # O modo portátil e RUSTINHO_DADOS têm prioridade sobre a pasta pessoal.
        self.assertFalse(programa.resolve().with_name("rustinho-portatil.txt").is_file())
        self.assertEqual(ambiente.get("RUSTINHO_DADOS"), pasta + "/banco")
        with subprocess.Popen([programa], env=ambiente) as processo:
            try:
                limite = time.monotonic() + 40
                tarefas = Path(f"/proc/{processo.pid}/task")
                corretor = None
                while time.monotonic() < limite:
                    self.assertIsNone(processo.poll(), "O programa fechou durante a abertura")
                    if corretor and not corretor.exists() and (Path(pasta) / "banco/rustinho.db").is_file():
                        return
                    for nome in tarefas.glob("*/comm"):
                        try:
                            if nome.read_bytes().strip() == b"corretor":
                                self.assertNotEqual(int(nome.parent.name), processo.pid)
                                self.assertIn(corretor, (None, nome), "Criou outro carregador")
                                corretor = nome
                        except (FileNotFoundError, ProcessLookupError):
                            continue
                    time.sleep(.01)
                self.assertIsNotNone(corretor, "O programa abriu sem iniciar o corretor em segundo plano")
                self.fail("O corretor não terminou ou o banco isolado não abriu")
            finally:
                if processo.poll() is None:
                    processo.terminate()
                    processo.wait(timeout=10)


if __name__ == "__main__":
    unittest.main()
