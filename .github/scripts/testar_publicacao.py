"""Ensaio da publicação de uma versão de teste, sem rede: artefatos inventados e os passos reais do rascunho."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import zipfile

import yaml

VERSAO = re.search(r'^version = "(.+)"', Path("Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
NOTAS = "instalador/portatil/NOTAS-DA-VERSAO.md"
MODELO = "884c7ef635cc757a9a7ea1232937c10f904ce6ab68c913929141c2281d46bdcd"
LINUX = f"Rustinho-{VERSAO}-Linux-x86_64.AppImage"
WINDOWS = f"Rustinho-{VERSAO}-Windows-portatil.zip"


def fluxo(nome):
    return yaml.safe_load(Path(f".github/workflows/{nome}.yml").read_text(encoding="utf-8"))


def comandos(nome, job):
    return "\n".join(p.get("run", "") for p in fluxo(nome)["jobs"][job]["steps"])


class Publicacao(unittest.TestCase):
    def test_primeira_tela_do_appimage(self):
        abrir = next(p["run"] for p in fluxo("verificar-pacotes")["jobs"]["linux"]["steps"]
                     if p.get("name", "").startswith("Abrir o AppImage"))
        conferir = abrir.strip().splitlines()[-1]
        boas_vindas = "332\t522\tVamos preparar este computador para a loja.\n"
        with tempfile.TemporaryDirectory() as pasta:
            saida = Path(pasta, "verificacao/saida.log")
            saida.parent.mkdir()
            for abriu, tela, aceita in [(1, boas_vindas, True), (0, boas_vindas, False), (1, "Rustinho\n", False)]:
                with self.subTest(abriu=abriu, tela=tela):
                    saida.write_text(tela, encoding="utf-8")
                    r = subprocess.run(["bash", "-eu", "-c", f"ok={abriu}\n{conferir}"], cwd=pasta)
                    self.assertEqual(r.returncode == 0, aceita)

    def test_versao_de_computador(self):
        self.assertIs(fluxo("ci")["jobs"]["validar"]["with"]["android"], False)
        passos = fluxo("validar")["jobs"]["formato"]["steps"]
        for passo in passos:
            if "versao_android.py" in passo.get("run", ""):
                self.assertEqual(passo.get("if"), "inputs.android")

    def test_notas(self):
        texto = Path(NOTAS).read_text(encoding="utf-8")
        for trecho in (VERSAO, "portas 47820 e 47821", "só com outro Rustinho portátil", "Laya", "abismo"):
            with self.subTest(trecho=trecho):
                self.assertIn(trecho, texto)
        self.assertNotIn("senha da rede", texto.lower())

    def test_leia_me_sem_pedir_dados_reais(self):
        texto = Path("instalador/portatil/LEIA-ME.txt").read_text(encoding="utf-8")
        self.assertNotIn("nota de compra de verdade", " ".join(texto.split()))
        self.assertNotIn("mande também o arquivo", texto.lower())

    def test_rascunho_da_tag(self):
        acao = fluxo("ci")["jobs"]["rascunho"]["steps"][-1]["with"]
        self.assertIn(NOTAS, acao["body_path"])
        self.assertIs(acao["draft"], True)
        self.assertIs(acao["make_latest"], False)
        self.assertIn("contains(github.ref_name, '-')", acao["prerelease"])
        self.assertEqual(acao["files"], "versao/*")

    def test_anexos(self):
        self.ensaiar(LINUX)

    def test_nome_de_outra_versao(self):
        self.ensaiar(LINUX.replace(VERSAO, "0.9.19-dev.1"))

    def ensaiar(self, linux):
        passos = fluxo("ci")["jobs"]["rascunho"]["steps"]
        juntar = next(p["run"] for p in passos if "portao.py" in p.get("run", ""))
        with tempfile.TemporaryDirectory() as d:
            raiz = Path(d)
            (raiz / ".github").symlink_to(Path(".github").resolve())
            (raiz / "Cargo.toml").write_text(f'version = "{VERSAO}"\n')
            for pasta, nome in (("Rustinho-Linux", linux), ("Rustinho-Windows-portatil", WINDOWS),
                                ("Rustinho-Windows", f"Rustinho-{VERSAO}-Windows-instalador.exe")):
                arq = raiz / "artefatos" / pasta / nome
                arq.parent.mkdir(parents=True)
                arq.write_bytes(nome.encode())
                Path(str(arq) + ".sha256").write_text(hashlib.sha256(nome.encode()).hexdigest() + "  " + nome)
            env = {k: v for k, v in os.environ.items() if not k.startswith(("GITHUB_", "RUSTINHO_"))}
            env.update(GITHUB_SHA="a" * 40, GITHUB_RUN_ID="123", RUSTINHO_ANDROID="nao",
                       NECESSARIOS=json.dumps({"formato": {"result": "success"}}))
            subprocess.run([sys.executable, ".github/scripts/manifesto.py", "artefatos", "artefatos/Manifesto"],
                           cwd=d, env=env, check=True, capture_output=True)
            r = subprocess.run(["bash", "-eo", "pipefail", "-c", juntar], cwd=d, env=env, capture_output=True, text=True)
            if linux != LINUX:
                self.assertNotEqual(r.returncode, 0)
                self.assertIn("nomes dos pacotes", r.stderr)
                return
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            saida = raiz / "versao"
            self.assertEqual({p.name for p in saida.iterdir()}, {LINUX, WINDOWS, "MANIFESTO.json", "SHA256SUMS.txt"})
            self.assertEqual({l.split()[1] for l in (saida / "SHA256SUMS.txt").read_text().splitlines()}, {LINUX, WINDOWS})
            self.assertEqual((saida / "MANIFESTO.json").read_bytes(), (raiz / "artefatos/Manifesto/MANIFESTO.json").read_bytes())

    def test_pacotes(self):
        for nome in ("validar", "validar-windows"):
            with self.subTest(nome=nome):
                env = fluxo(nome)["env"]
                self.assertEqual(env.get("LAYA_VERSAO"), "laya-v1-8000")
                self.assertEqual(env.get("LAYA_SHA256"), MODELO)
                win = comandos(nome, "pacote-windows")
                for trecho in ("LAYA_VERSAO/laya.bin", "LICENCA-LAYA.txt", "if (-not $vivo)", "conferir_portatil.py"):
                    self.assertIn(trecho, win)
        linux = comandos("validar", "pacote-linux")
        for trecho in ("$LAYA_VERSAO/laya.bin", "$r/usr/share/rustinho/laya.bin",
                       "$r/usr/share/rustinho/LICENCA-LAYA.txt", "$r/usr/share/rustinho/LICENCA.txt"):
            self.assertIn(trecho, linux)

    def test_etiquetas(self):
        self.assertIn("app/testes/etiquetas_oferta.cpp", comandos("validar", "programa-e-telas"))

    def test_zip_final(self):
        with tempfile.TemporaryDirectory() as d:
            zipado = Path(d) / WINDOWS
            modelo = b"modelo de ensaio"
            arquivos = {"rustinho.exe": b"exe", "laya.bin": modelo,
                        "LICENCA-LAYA.txt": Path("instalador/laya/LICENCA-LAYA.txt").read_bytes(),
                        "LICENCA.txt": Path("LICENSE").read_bytes()}
            for f in ("rustinho-portatil.txt", "LEIA-ME.txt"):
                arquivos[f] = Path("instalador/portatil", f).read_bytes()
            for trocar in ("", "windows", "laya.bin", "LICENCA-LAYA.txt", "rustinho-portatil.txt", "dados/rustinho.db"):
                with self.subTest(trocar=trocar):
                    itens = dict(arquivos)
                    if trocar == "windows":
                        for nome in ("LICENCA.txt", "rustinho-portatil.txt", "LEIA-ME.txt"):
                            itens[nome] = itens[nome].decode().replace("\n", "\r\n").encode("utf-8-sig")
                    elif trocar:
                        itens[trocar] = b"errado"
                    with zipfile.ZipFile(zipado, "w") as z:
                        for f, dados in itens.items():
                            caminho = f"{zipado.stem}/{f}"
                            z.writestr(caminho.replace("/", "\\") if trocar == "windows" else caminho, dados)
                    r = subprocess.run([sys.executable, ".github/scripts/conferir_portatil.py", zipado],
                                       env=dict(os.environ, LAYA_SHA256=hashlib.sha256(modelo).hexdigest()),
                                       capture_output=True, text=True)
                    self.assertEqual(r.returncode, 0 if trocar in ("", "windows") else 1, r.stderr)


if __name__ == "__main__":
    unittest.main()
