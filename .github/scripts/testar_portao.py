#!/usr/bin/env python3
"""Testes do manifesto e do Portão com o Android desligado e ligado (T050, 19/11/2026).

Decisão do proprietário (19/11/2026, 23h25): o Android saiu do escopo até ele
pedir de volta. A CI tem uma chave única (`android` no ci.yml); desligada, os
jobs `apk` e `emulador` são pulados, o manifesto não lista APK e o Portão exige
exatamente os 3 pacotes do computador, sem nenhum APK.

Cada caso monta uma pasta de artefatos falsa, roda o manifesto.py e o portao.py
de verdade (como na CI) num repositório git temporário, e confere a saída.
Roda no job "formato" da CI e à mão:

    python3 .github/scripts/testar_portao.py
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
from versao_android import codigo  # noqa: E402

VERSAO = "0.9.18-dev.3.3"
COMPUTADOR = [
    ("Rustinho-Linux", f"Rustinho-{VERSAO}-Linux-x86_64.AppImage"),
    ("Rustinho-Windows", f"Rustinho-{VERSAO}-Windows-instalador.exe"),
    ("Rustinho-Windows-portatil", f"Rustinho-{VERSAO}-Windows-portatil.zip"),
]
ANDROID = [
    ("Rustinho-Android", f"Rustinho-{VERSAO}-Android.apk"),
    ("Rustinho-Android-32bits", f"Rustinho-{VERSAO}-Android-32bits.apk"),
]
JOBS_COMPUTADOR = ["formato", "nucleo-linux", "nucleo-windows", "programa-e-telas", "pacote-linux",
                   "pacote-windows", "verificar"]
CHAVE = "AB" * 32
NECESSARIOS_DO_MANIFESTO = ("    needs: [formato, nucleo-linux, nucleo-windows, programa-e-telas, pacote-linux, "
                            "pacote-windows, verificar, apk, emulador]")


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, "-c", "user.name=teste", "-c", "user.email=teste@exemplo.invalid",
                           *args], check=True, capture_output=True, text=True).stdout.strip()


class Caso:
    """Um repositório temporário com Cargo.toml, uma etiqueta v<versão> e uma pasta de artefatos."""

    def __init__(self):
        self.raiz = tempfile.mkdtemp(prefix="testar_portao_")
        self.repo = os.path.join(self.raiz, "repo")
        os.makedirs(os.path.join(self.repo, "android", "rust"))
        for arq in ("Cargo.toml", os.path.join("android", "rust", "Cargo.toml")):
            with open(os.path.join(self.repo, arq), "w", encoding="utf-8") as f:
                f.write(f'[package]\nname = "teste"\nversion = "{VERSAO}"\n')
        git(self.repo, "init", "-q")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "teste")
        git(self.repo, "tag", f"v{VERSAO}")
        self.commit = git(self.repo, "rev-parse", "HEAD")
        self.artefatos = os.path.join(self.repo, "artefatos")
        os.makedirs(self.artefatos)

    def pacote(self, artefato, arquivo, conteudo=None):
        pasta = os.path.join(self.artefatos, artefato)
        os.makedirs(pasta, exist_ok=True)
        caminho = os.path.join(pasta, arquivo)
        with open(caminho, "wb") as f:
            f.write(conteudo or f"pacote {arquivo}".encode())
        h = subprocess.run(["sha256sum", caminho], capture_output=True, text=True, check=True).stdout.split()[0]
        with open(caminho + ".sha256", "w", encoding="utf-8") as f:
            f.write(f"{h}  {arquivo}\n")
        if arquivo.endswith(".apk"):
            for nome, texto in (("versao.txt", f"VERSAO={VERSAO}\nCODIGO={codigo(VERSAO)}\n"),
                                ("assinatura.txt", "loja\n"), ("certificado.txt", CHAVE + "\n")):
                with open(os.path.join(pasta, nome), "w", encoding="utf-8") as f:
                    f.write(texto)

    def env(self, android, ref, extra=None):
        e = {k: v for k, v in os.environ.items() if not k.startswith(("GITHUB_", "RUSTINHO_", "ANDROID_"))}
        e.update({"GITHUB_SHA": self.commit, "GITHUB_RUN_ID": "123", "GITHUB_REF": ref})
        if android is not None:
            e["RUSTINHO_ANDROID"] = android
        e.update(extra or {})
        return e

    def manifesto(self, jobs, android, ref="refs/heads/ensaio/teste"):
        e = self.env(android, ref)
        e["NECESSARIOS"] = json.dumps({j: {"result": r} for j, r in jobs.items()})
        r = subprocess.run([sys.executable, "-I", os.path.join(AQUI, "manifesto.py"), "artefatos",
                            os.path.join("artefatos", "Manifesto")], cwd=self.repo, env=e,
                           capture_output=True, text=True)
        with open(os.path.join(self.artefatos, "Manifesto", "MANIFESTO.json"), encoding="utf-8") as f:
            return r, json.load(f)

    def portao(self, android, ref="refs/heads/ensaio/teste", extra=None):
        return subprocess.run([sys.executable, "-I", os.path.join(AQUI, "portao.py"), "artefatos"], cwd=self.repo,
                              env=self.env(android, ref, extra), capture_output=True, text=True)

    def limpar(self):
        shutil.rmtree(self.raiz, ignore_errors=True)


def jobs_sem_android(**mudar):
    j = {n: "success" for n in JOBS_COMPUTADOR}
    j.update({"apk": "skipped", "emulador": "skipped"})
    j.update({k.replace("_", "-"): v for k, v in mudar.items()})
    return j


def jobs_com_android(**mudar):
    j = {n: "success" for n in JOBS_COMPUTADOR + ["apk", "emulador"]}
    j.update({k.replace("_", "-"): v for k, v in mudar.items()})
    return j


class SemAndroid(unittest.TestCase):
    """A chave desligada (o escopo atual)."""

    def setUp(self):
        self.c = Caso()
        for artefato, arquivo in COMPUTADOR:
            self.c.pacote(artefato, arquivo)

    def tearDown(self):
        self.c.limpar()

    def test_ramo_aprova_com_os_3_pacotes_do_computador(self):
        r, m = self.c.manifesto(jobs_sem_android(), "nao")
        self.assertTrue(m["aprovado"], r.stdout + r.stderr)
        self.assertIs(m.get("android"), False)
        self.assertEqual(sorted(p["artefato"] for p in m["pacotes"]), sorted(a for a, _ in COMPUTADOR))
        p = self.c.portao("nao")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_etiqueta_aprova_sem_chave_do_android(self):
        ref = f"refs/tags/v{VERSAO}"
        r, m = self.c.manifesto(jobs_sem_android(), "nao", ref)
        self.assertTrue(m["aprovado"], r.stdout + r.stderr)
        p = self.c.portao("nao", ref)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("Android fora do escopo", p.stdout)

    def test_etiqueta_de_outra_versao_reprova(self):
        p0 = self.c.manifesto(jobs_sem_android(), "nao", "refs/tags/v9.9.9")[0]
        p = self.c.portao("nao", "refs/tags/v9.9.9")
        self.assertNotEqual(p.returncode, 0, p0.stdout + p.stdout)

    def test_falta_o_appimage_reprova(self):
        os.remove(os.path.join(self.c.artefatos, "Rustinho-Linux", COMPUTADOR[0][1]))
        self.c.manifesto(jobs_sem_android(), "nao")
        p = self.c.portao("nao")
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertIn("Rustinho-Linux", p.stdout)

    def test_appimage_repetido_reprova(self):
        # T050-R3b: dois arquivos no artefato do Linux são 4 pacotes, não 3.
        self.c.pacote("Rustinho-Linux", f"Rustinho-{VERSAO}-Linux-x86_64-outro.AppImage")
        self.c.manifesto(jobs_sem_android(), "nao")
        p = self.c.portao("nao")
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertIn("repetidos ['Rustinho-Linux']", p.stdout)

    def test_falta_o_portatil_reprova(self):
        os.remove(os.path.join(self.c.artefatos, "Rustinho-Windows-portatil", COMPUTADOR[2][1]))
        self.c.manifesto(jobs_sem_android(), "nao")
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_um_job_do_computador_reprovado_reprova(self):
        for job in JOBS_COMPUTADOR:
            with self.subTest(job=job):
                _, m = self.c.manifesto(jobs_sem_android(**{job: "failure"}), "nao")
                self.assertFalse(m["aprovado"])
                self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_um_job_do_computador_pulado_reprova(self):
        _, m = self.c.manifesto(jobs_sem_android(verificar="skipped"), "nao")
        self.assertFalse(m["aprovado"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_apk_que_rodou_com_a_chave_desligada_reprova(self):
        # Desligado quer dizer desligado: um job do Android que rodou (por engano no workflow) reprova.
        _, m = self.c.manifesto(jobs_sem_android(apk="success"), "nao")
        self.assertFalse(m["aprovado"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_apk_nos_artefatos_nao_entra_no_manifesto(self):
        for artefato, arquivo in ANDROID:
            self.c.pacote(artefato, arquivo)
        _, m = self.c.manifesto(jobs_sem_android(), "nao")
        self.assertFalse([p for p in m["pacotes"] if p["arquivo"].endswith(".apk")])
        with open(os.path.join(self.c.artefatos, "Manifesto", "SHA256SUMS.txt"), encoding="utf-8") as f:
            self.assertNotIn(".apk", f.read())

    def test_apk_enfiado_no_manifesto_reprova_no_portao(self):
        _, m = self.c.manifesto(jobs_sem_android(), "nao")
        artefato, arquivo = ANDROID[0]
        self.c.pacote(artefato, arquivo)
        caminho = os.path.join(self.c.artefatos, artefato, arquivo)
        with open(caminho + ".sha256", encoding="utf-8") as f:
            h = f.read().split()[0]
        m["pacotes"].append({"artefato": artefato, "arquivo": arquivo, "bytes": 1, "sha256": h, "anotado_no_job": h})
        with open(os.path.join(self.c.artefatos, "Manifesto", "MANIFESTO.json"), "w", encoding="utf-8") as f:
            json.dump(m, f)
        with open(os.path.join(self.c.artefatos, "Manifesto", "SHA256SUMS.txt"), "a", encoding="utf-8") as f:
            f.write(f"{h}  {arquivo}\n")
        p = self.c.portao("nao")
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertIn("Rustinho-Android", p.stdout)

    def test_chave_diferente_entre_manifesto_e_portao_reprova(self):
        self.c.manifesto(jobs_sem_android(), "nao")
        p = self.c.portao("sim")
        self.assertNotEqual(p.returncode, 0)
        # T050-R2: pela conferência da chave (a dos jobs e a dos pacotes também reprovam, mas não provam esta).
        self.assertIn("a chave do Android do manifesto (False) é diferente da do Portão ('sim')", p.stdout)

    def test_chave_ausente_ou_estranha_reprova(self):
        r, m = self.c.manifesto(jobs_sem_android(), None)
        self.assertFalse(m["aprovado"], r.stdout)
        self.c.manifesto(jobs_sem_android(), "nao")
        for valor in (None, "", "talvez"):
            with self.subTest(valor=valor):
                self.assertNotEqual(self.c.portao(valor).returncode, 0)

    def test_notas_dizem_que_o_android_esta_fora(self):
        self.c.manifesto(jobs_sem_android(), "nao")
        with open(os.path.join(self.c.artefatos, "Manifesto", "NOTAS.md"), encoding="utf-8") as f:
            notas = f.read()
        self.assertIn("Android: fora do escopo", notas)
        self.assertNotIn("Moto e6i", notas)


class ComAndroid(unittest.TestCase):
    """A chave ligada: o comportamento de antes (para quando o Android voltar)."""

    def setUp(self):
        self.c = Caso()
        for artefato, arquivo in COMPUTADOR + ANDROID:
            self.c.pacote(artefato, arquivo)

    def tearDown(self):
        self.c.limpar()

    def test_ramo_aprova_com_os_5_pacotes(self):
        r, m = self.c.manifesto(jobs_com_android(), "sim")
        self.assertTrue(m["aprovado"], r.stdout + r.stderr)
        self.assertEqual(len(m["pacotes"]), 5)
        p = self.c.portao("sim")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_etiqueta_sem_a_chave_da_loja_reprova(self):
        ref = f"refs/tags/v{VERSAO}"
        self.c.manifesto(jobs_com_android(), "sim", ref)
        p = self.c.portao("sim", ref)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("ANDROID_CHAVE_IMPRESSAO vazia", p.stdout)

    def test_etiqueta_com_a_chave_da_loja_aprova(self):
        ref = f"refs/tags/v{VERSAO}"
        self.c.manifesto(jobs_com_android(), "sim", ref)
        p = self.c.portao("sim", ref, {"ANDROID_CHAVE_IMPRESSAO": CHAVE})
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_sexto_pacote_reprova(self):
        # T050-R3a: com a chave ligada, "exatamente 5" (antes: "pelo menos 5", e um 6º passava).
        self.c.pacote("Rustinho-Windows-portatil", f"Rustinho-{VERSAO}-Windows-portatil-outro.zip")
        self.c.manifesto(jobs_com_android(), "sim")
        p = self.c.portao("sim")
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertIn("repetidos ['Rustinho-Windows-portatil']", p.stdout)

    def test_falta_um_apk_reprova(self):
        os.remove(os.path.join(self.c.artefatos, "Rustinho-Android-32bits", ANDROID[1][1]))
        self.c.manifesto(jobs_com_android(), "sim")
        self.assertNotEqual(self.c.portao("sim").returncode, 0)

    def test_apk_pulado_com_a_chave_ligada_reprova(self):
        _, m = self.c.manifesto(jobs_com_android(apk="skipped", emulador="skipped"), "sim")
        self.assertFalse(m["aprovado"])
        self.assertNotEqual(self.c.portao("sim").returncode, 0)


class Portatil(unittest.TestCase):
    PASTA = os.path.join(AQUI, "..", "workflows")

    def fluxos(self):
        import yaml
        for nome in ("validar.yml", "validar-windows.yml"):
            with open(os.path.join(self.PASTA, nome), encoding="utf-8") as f:
                fluxo = yaml.safe_load(f)
            passos = fluxo["jobs"]["pacote-windows"]["steps"]
            yield nome, fluxo["env"], "\n".join(p.get("run", "") for p in passos)

    def test_mesmo_laya_nos_dois_pacotes(self):
        referencia = next(self.fluxos())[1]
        for nome, env, comandos in self.fluxos():
            with self.subTest(nome=nome):
                for chave in ("LAYA_VERSAO", "LAYA_SHA256"):
                    self.assertEqual(env.get(chave), referencia[chave])
                montagem = comandos.split("Copy-Item -Recurse dist $p")[0]
                self.assertIn(r"$env:LAYA_VERSAO/laya.bin", montagem)
                self.assertIn(r"Get-FileHash dist\laya.bin -Algorithm SHA256", montagem)
                self.assertIn("if ($hash -ne $env:LAYA_SHA256) { throw", montagem)
                self.assertIn("Copy-Item instalador\\laya\\LICENCA-LAYA.txt dist\\", montagem)

    def test_recusa_portatil_que_fecha_depois_de_criar_o_banco(self):
        for nome, _, comandos in self.fluxos():
            with self.subTest(nome=nome):
                abertura = comandos.split("$vivo = -not $proc.HasExited", 1)[1].split("Compress-Archive")[0]
                self.assertTrue("if (-not $vivo) { throw" in abertura)


class FormaDaChave(unittest.TestCase):
    """A regra 6 do conferir_portao.py: a chave do Android igual nos quatro lugares, e só ela pula jobs."""

    PASTA = os.path.join(AQUI, "..", "workflows")

    def setUp(self):
        self.raiz = tempfile.mkdtemp(prefix="testar_forma_")
        for arq in os.listdir(self.PASTA):
            dst = os.path.join(self.raiz, arq)
            shutil.copyfile(os.path.join(self.PASTA, arq), dst)
            os.chmod(dst, 0o644)

    def tearDown(self):
        shutil.rmtree(self.raiz, ignore_errors=True)

    def mudar(self, arq, antes, depois):
        caminho = os.path.join(self.raiz, arq)
        with open(caminho, encoding="utf-8") as f:
            texto = f.read()
        self.assertEqual(texto.count(antes), 1, f"{arq}: o trecho a mudar não é único: {antes!r}")
        with open(caminho, "w", encoding="utf-8") as f:
            f.write(texto.replace(antes, depois))

    def conferir(self):
        return subprocess.run([sys.executable, "-I", os.path.join(AQUI, "conferir_portao.py"), self.raiz],
                              capture_output=True, text=True)

    def reprova_com(self, trecho):
        """Reprova, e pela regra certa (T050-R1: não basta o código de saída)."""
        r = self.conferir()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn(trecho, r.stdout, r.stdout + r.stderr)

    def test_os_workflows_do_projeto_passam(self):
        r = self.conferir()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("Android fora do escopo", r.stdout)

    def test_ligar_so_no_validar_reprova(self):
        self.mudar("ci.yml", "      android: false\n", "      android: true\n")
        self.reprova_com("ci.yml: o portao tem RUSTINHO_ANDROID 'nao', diferente do android: True do validar")

    def test_portao_diferente_do_validar_reprova(self):
        # Só o RUSTINHO_ANDROID do job do Portão muda (o bloco vai de "  portao:" até "  rascunho:").
        caminho = os.path.join(self.raiz, "ci.yml")
        with open(caminho, encoding="utf-8") as f:
            texto = f.read()
        a, b = texto.index("  portao:\n"), texto.index("  rascunho:\n")
        bloco = texto[a:b]
        self.assertEqual(bloco.count('RUSTINHO_ANDROID: "nao"'), 1)
        with open(caminho, "w", encoding="utf-8") as f:
            f.write(texto[:a] + bloco.replace('RUSTINHO_ANDROID: "nao"', 'RUSTINHO_ANDROID: "sim"') + texto[b:])
        self.reprova_com("ci.yml: o portao tem RUSTINHO_ANDROID 'sim', diferente do android: False do validar")

    def test_job_do_computador_pulado_pela_chave_reprova(self):
        self.mudar("validar.yml", "  pacote-linux:\n", "  pacote-linux:\n    if: inputs.android\n")
        self.reprova_com("validar.yml: o job pacote-linux não pode ter if")

    def test_apk_sem_a_chave_reprova(self):
        self.mudar("validar.yml", "  apk:\n    if: inputs.android\n", "  apk:\n")
        self.reprova_com("validar.yml: o job apk tem de ter if: inputs.android")

    def test_emulador_sem_a_chave_reprova(self):
        # T050-R3c.
        self.mudar("validar.yml", "  emulador:\n    needs: apk\n    if: inputs.android\n", "  emulador:\n    needs: apk\n")
        self.reprova_com("validar.yml: o job emulador tem de ter if: inputs.android")

    def test_manifesto_com_outra_condicao_reprova(self):
        # T050-R3c: o manifesto roda sempre; pulado, a execução ficaria sem MANIFESTO.json.
        self.mudar("validar.yml", NECESSARIOS_DO_MANIFESTO + "\n    if: always()\n",
                   NECESSARIOS_DO_MANIFESTO + "\n    if: inputs.android\n")
        self.reprova_com("validar.yml: o manifesto tem de ter if: always()")

    def test_manifesto_com_a_chave_fixa_reprova(self):
        self.mudar("validar.yml", "RUSTINHO_ANDROID: ${{ inputs.android && 'sim' || 'nao' }}", "RUSTINHO_ANDROID: nao")
        self.reprova_com("validar.yml: o passo do manifesto tem de ter RUSTINHO_ANDROID")

    def test_entrada_ligada_por_padrao_reprova(self):
        self.mudar("validar.yml", "        type: boolean\n        required: false\n        default: false\n",
                   "        type: boolean\n        required: false\n        default: true\n")
        self.reprova_com("validar.yml: a entrada android tem de ser booleana com padrão false")

    def test_cache_cargo_sem_bloqueio_em_tag_reprova(self):
        # T112 + INT9-R5: remover o bloqueio de tag v* em qualquer actions/cache reprova.
        caminho = os.path.join(self.raiz, "validar.yml")
        with open(caminho, encoding="utf-8") as f:
            texto = f.read()
        alvo = "      - name: Cache Cargo (desligado em tag v*, INT9-R5)\n        if: ${{ !startsWith(github.ref, 'refs/tags/v') }}\n"
        self.assertIn(alvo, texto)
        with open(caminho, "w", encoding="utf-8") as f:
            f.write(texto.replace(alvo, "      - name: Cache Cargo (desligado em tag v*, INT9-R5)\n", 1))
        self.reprova_com("usa actions/cache sem desligar em tag v* (INT9-R5)")

    def test_shards_telas_diferente_no_manifesto_reprova(self):
        self.mudar("validar.yml", '          RUSTINHO_SHARDS_TELAS: "6"\n', '          RUSTINHO_SHARDS_TELAS: "4"\n')
        self.reprova_com("RUSTINHO_SHARDS_TELAS='4', diferente dos 6 shard(s) esperados de programa-e-telas")

    def test_remover_matrix_e_shards_telas_reprova(self):
        self.mudar("validar.yml", "    strategy:\n      fail-fast: false\n      matrix:\n        shard: [1, 2, 3, 4, 5, 6]\n", "")
        self.mudar("validar.yml", '          RUSTINHO_SHARDS_TELAS: "6"\n', "")
        self.reprova_com("RUSTINHO_SHARDS_TELAS=None, diferente dos 1 shard(s) esperados de programa-e-telas")

    def test_setup_java_cache_sem_bloqueio_em_tag_reprova(self):
        self.mudar("validar.yml", "          cache: ${{ !startsWith(github.ref, 'refs/tags/v') && 'gradle' || '' }}\n",
                   "          cache: gradle\n")
        self.reprova_com("usa cache do Java/Gradle sem desligar em tag v* (INT9-R5)")

    def test_validar_windows_com_push_reprova(self):
        self.mudar("validar-windows.yml", "on:\n  workflow_dispatch:\n", "on:\n  push:\n  workflow_dispatch:\n")
        self.reprova_com("validar-windows.yml só pode disparar por workflow_dispatch")


class CoberturaShardsT112(unittest.TestCase):
    """T112: particionamento LPT e verificação estrita de cobertura de shards, roteiros e QML no manifesto e Portão."""

    RAIZ_REAL = os.path.abspath(os.path.join(AQUI, "..", ".."))

    def setUp(self):
        import particionar_telas
        self.pt = particionar_telas
        self.c = Caso()
        for artefato, arquivo in COMPUTADOR:
            self.c.pacote(artefato, arquivo)
        # Copia o catálogo real de app/testes/*.py (somente nomes/estrutura) para testar contra o projeto real.
        dest_testes = os.path.join(self.c.repo, "app", "testes")
        os.makedirs(dest_testes, exist_ok=True)
        for arq in os.listdir(os.path.join(self.RAIZ_REAL, "app", "testes")):
            if arq.endswith(".py"):
                shutil.copy(os.path.join(self.RAIZ_REAL, "app", "testes", arq), os.path.join(dest_testes, arq))

    def tearDown(self):
        self.c.limpar()

    def popular_shards_completos(self, total=6):
        suites_nucleo = (
            ("Testes-Linux-debug", "nucleo-debug.txt"),
            ("Testes-Linux-debug", "nucleo-debug-rede.txt"),
            ("Testes-Linux-release", "nucleo-release.txt"),
            ("Testes-Linux-release", "nucleo-release-rede.txt"),
            ("Testes-Windows-lib", "nucleo-windows-lib.txt"),
            ("Testes-Windows-lib", "nucleo-windows-lib-rede.txt"),
            ("Testes-Windows-integracao", "nucleo-windows-integracao.txt"),
            ("Testes-Windows-integracao", "nucleo-windows-integracao-rede.txt"),
        )
        for pasta_s, arq_s in suites_nucleo:
            ds = os.path.join(self.c.artefatos, pasta_s)
            os.makedirs(ds, exist_ok=True)
            with open(os.path.join(ds, arq_s), "w", encoding="utf-8") as f:
                f.write("test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s\n")

        unidades = self.pt.catalogo(self.c.repo)
        grupos = self.pt.particionar(unidades, total)
        for sh, lista_u in grupos.items():
            d = os.path.join(self.c.artefatos, f"Telas-Linux-shard-{sh}")
            os.makedirs(d, exist_ok=True)
            with open(os.path.join(d, "telas-resultado.txt"), "w", encoding="utf-8") as f:
                for u in lista_u:
                    f.write(f"{u['id']}\tok\t12.30\n")
            with open(os.path.join(d, "telas.txt"), "w", encoding="utf-8") as f:
                f.write(f"commit: {self.c.commit}\n")
            if sh == 1:
                with open(os.path.join(d, "testes-programa.txt"), "w", encoding="utf-8") as f:
                    f.write("test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s\n")
                with open(os.path.join(d, "qml-resultado.txt"), "w", encoding="utf-8") as f:
                    for q in self.pt.listar_qml(self.c.repo):
                        f.write(f"{q}\tok\n")
                with open(os.path.join(d, "soltos-resultado.txt"), "w", encoding="utf-8") as f:
                    for s in self.pt.listar_soltos(self.c.repo):
                        f.write(f"{s}\tok\n")
        return unidades, grupos

    def rodar_manifesto_com_shards(self, total=6):
        e = self.c.env("nao", "refs/heads/ensaio/t112", {"RUSTINHO_SHARDS_TELAS": str(total)})
        e["NECESSARIOS"] = json.dumps({j: {"result": r} for j, r in jobs_sem_android().items()})
        r = subprocess.run([sys.executable, "-I", os.path.join(AQUI, "manifesto.py"), "artefatos",
                            os.path.join("artefatos", "Manifesto")], cwd=self.c.repo, env=e,
                           capture_output=True, text=True)
        with open(os.path.join(self.c.artefatos, "Manifesto", "MANIFESTO.json"), encoding="utf-8") as f:
            return r, json.load(f)

    def test_dev4_executa_so_roteiros_de_computador(self):
        unidades = self.pt.catalogo(self.RAIZ_REAL)
        somente_celular = {"telas_i8_busca_celular", "telas_i8_revisao", "telas_toque_celular"}
        self.assertFalse(somente_celular.intersection(u["roteiro"] for u in unidades))
        self.assertFalse(any(u["env"].get("RUSTINHO_CASOS_CELULAR") == "1" for u in unidades))
        self.assertIn("telas_voltar_android__computador", {u["id"] for u in unidades})
        for nome in ("telas_unidades", "telas_lista_pecas"):
            self.assertIn(nome, {u["roteiro"] for u in unidades})

    def test_catalogo_cobre_100_por_cento_dos_roteiros_sem_duplicacao(self):
        roteiros = {os.path.splitext(os.path.basename(r))[0] for r in self.pt.listar_roteiros(self.RAIZ_REAL)}
        unidades = self.pt.catalogo(self.RAIZ_REAL)
        self.assertGreaterEqual(len(roteiros), 50)
        self.assertEqual({u["roteiro"] for u in unidades}, roteiros)
        ids = [u["id"] for u in unidades]
        self.assertEqual(len(ids), len(set(ids)), "IDs duplicados no catálogo")
        grupos = self.pt.particionar(unidades, 6)
        uniao = [u["id"] for g in grupos.values() for u in g]
        self.assertEqual(sorted(uniao), sorted(ids))

    def test_roteiros_so_locais_da_t023_fora_do_catalogo(self):
        # Parecer 120 A-1: a campanha L5 (~30 min por Qt) roda só pelo executor, fora da CI. Os dados da dev.2 estão
        # aposentados (saem sempre com 2).
        roteiros = {os.path.basename(r) for r in self.pt.listar_roteiros(self.RAIZ_REAL)}
        for so_local in ("telas_beta_t023_l5_campanha.py", "telas_beta_t023_dados_dev2.py", "telas_t023_fechamento.py"):
            self.assertTrue(os.path.isfile(os.path.join(self.RAIZ_REAL, "app", "testes", so_local)), so_local)
            self.assertNotIn(so_local, roteiros)

    def test_shards_completos_aprovam_manifesto_e_portao(self):
        self.popular_shards_completos(6)
        r, m = self.rodar_manifesto_com_shards(6)
        self.assertTrue(m["aprovado"], r.stdout + r.stderr + str(m["problemas"]))
        self.assertIs(m["roteiros_de_tela"]["cobertura_verificada"], True)
        p = self.c.portao("nao")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("cobertura de telas verificada", p.stdout)

    def test_shard_faltando_reprova(self):
        self.popular_shards_completos(6)
        shutil.rmtree(os.path.join(self.c.artefatos, "Telas-Linux-shard-4"))
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("shards de telas ausentes: [4]" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_um_roteiro_omitido_em_um_shard_reprova(self):
        self.popular_shards_completos(6)
        arq = os.path.join(self.c.artefatos, "Telas-Linux-shard-2", "telas-resultado.txt")
        with open(arq, encoding="utf-8") as f:
            linhas = f.read().splitlines()
        with open(arq, "w", encoding="utf-8") as f:
            f.write("\n".join(linhas[1:]) + "\n")
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("roteiros/unidades de tela omitidos" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_qml_omitido_reprova(self):
        self.popular_shards_completos(6)
        arq = os.path.join(self.c.artefatos, "Telas-Linux-shard-1", "qml-resultado.txt")
        with open(arq, encoding="utf-8") as f:
            linhas = f.read().splitlines()
        with open(arq, "w", encoding="utf-8") as f:
            f.write("\n".join(linhas[1:]) + "\n")
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("testes QML omitidos" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def _soltos(self):
        arq = os.path.join(self.c.artefatos, "Telas-Linux-shard-1", "soltos-resultado.txt")
        with open(arq, encoding="utf-8") as f:
            linhas = f.read().splitlines()
        self.assertTrue(linhas, "INSTRUMENTAÇÃO: o repositório do teste não tem testes soltos")
        return arq, linhas

    def test_solto_omitido_reprova(self):
        # Revisão 13, ressalva 4: o manifesto confere os testes soltos como confere os QML.
        self.popular_shards_completos(6)
        arq, linhas = self._soltos()
        with open(arq, "w", encoding="utf-8") as f:
            f.write("\n".join(linhas[1:]) + "\n")
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("testes soltos omitidos" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_solto_reprovado_reprova(self):
        self.popular_shards_completos(6)
        arq, linhas = self._soltos()
        nome = linhas[0].split("\t")[0]
        with open(arq, "w", encoding="utf-8") as f:
            f.write("\n".join([f"{nome}\tfalhou"] + linhas[1:]) + "\n")
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("testes soltos reprovados" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_solto_nao_medido_aparece_em_nao_validado(self):
        self.popular_shards_completos(6)
        with open(os.path.join(self.c.artefatos, "Telas-Linux-shard-1", "soltos.txt"), "w", encoding="utf-8") as f:
            f.write("=== icone_recorte_t078\nNÃO MEDIDO (inconclusivo): desenho normal\n")
        _, m = self.rodar_manifesto_com_shards(6)
        with open(os.path.join(self.c.artefatos, "Manifesto", "NOTAS.md"), encoding="utf-8") as f:
            notas = f.read()
        nao_validado = notas.split("## Não validado", 1)[1].split("## Arquivos", 1)[0]
        self.assertIn("NÃO MEDIDO (inconclusivo): desenho normal", nao_validado)

    def test_testes_programa_ausente_reprova(self):
        self.popular_shards_completos(6)
        os.remove(os.path.join(self.c.artefatos, "Telas-Linux-shard-1", "testes-programa.txt"))
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("testes do programa" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_suite_windows_ausente_reprova(self):
        self.popular_shards_completos(6)
        shutil.rmtree(os.path.join(self.c.artefatos, "Testes-Windows-integracao"))
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("suítes do núcleo ausentes" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)

    def test_suite_truncada_sem_test_result_reprova(self):
        self.popular_shards_completos(6)
        with open(os.path.join(self.c.artefatos, "Testes-Linux-release", "nucleo-release.txt"), "w", encoding="utf-8") as f:
            f.write("compilando...\n")
        _, m = self.rodar_manifesto_com_shards(6)
        self.assertFalse(m["aprovado"])
        self.assertTrue(any("incompleta ou truncada" in p for p in m["problemas"]), m["problemas"])
        self.assertNotEqual(self.c.portao("nao").returncode, 0)


def _baixar():
    import importlib.util
    spec = importlib.util.spec_from_file_location("baixar_artefatos", os.path.join(AQUI, "baixar_artefatos.py"))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


GH_FALSO = r"""#!/usr/bin/env python3
import json, os, sys
cfg = json.load(open(os.environ["GH_FALSO_CFG"]))
a = sys.argv[1:]
with open(cfg["log"], "a") as f:
    f.write(" ".join(a) + "\n")
if cfg.get("falhar"):
    sys.stderr.write("HTTP 403: Resource not accessible by integration\n")
    sys.exit(1)
assert a[0] == "api"
if a[1] == "--paginate":
    exec_id = a[2].split("/runs/")[1].split("/")[0]
    if exec_id != cfg["execucao"]:
        sys.stderr.write("HTTP 404: execução errada\n")
        sys.exit(1)
    sys.stdout.write(cfg["lista"])
elif a[1].endswith("/zip") and cfg.get("dormir"):
    import time
    time.sleep(cfg["dormir"])
elif a[1].endswith("/zip"):
    ident = a[1].split("/artifacts/")[1].split("/")[0]
    sys.stdout.buffer.write(open(os.path.join(cfg["zips"], ident + ".zip"), "rb").read())
else:
    sys.stderr.write("HTTP 404: sem --paginate na lista\n")
    sys.exit(1)
"""


def _zip(arquivos):
    import io
    import zipfile
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for nome, conteudo in arquivos.items():
            z.writestr(nome, conteudo)
    return buf.getvalue()


class BaixarArtefatos(unittest.TestCase):
    """T031: de cada nome, o artefato mais novo pela data (não pelo maior ID)."""

    def setUp(self):
        self.b = _baixar()

    def ids(self, linhas):
        esc, deix = self.b.escolher(linhas)
        return {n: v[0] for n, v in esc.items()}, deix

    def test_manifesto_da_segunda_tentativa_vence_mesmo_com_id_menor(self):
        # O caso real (45718798615): o Manifesto da 1ª tentativa tem ID MAIOR que o da 2ª.
        esc, deix = self.ids(["Manifesto\t15073870866\t2026-11-25T23:44:59Z\tfalse",
                              "Manifesto\t15073369395\t2026-11-26T00:07:30Z\tfalse"])
        self.assertEqual(esc, {"Manifesto": 15073369395})
        self.assertEqual(deix, {"Manifesto": [15073870866]})

    def test_varios_nomes_e_tres_copias(self):
        esc, deix = self.ids([
            "Telas-Linux-shard-3\t30\t2026-11-25T23:25:17Z\tfalse",
            "Telas-Linux-shard-3\t10\t2026-11-26T01:00:00Z\tfalse",
            "Telas-Linux-shard-3\t20\t2026-11-26T00:07:06Z\tfalse",
            "Manifesto\t5\t2026-11-26T00:07:30Z\tfalse",
            "Rustinho-Linux\t7\t2026-11-25T23:10:00Z\tfalse",
        ])
        self.assertEqual(esc, {"Telas-Linux-shard-3": 10, "Manifesto": 5, "Rustinho-Linux": 7})
        self.assertEqual(deix, {"Telas-Linux-shard-3": [30, 20]})

    def test_expirado_nao_conta_nem_quando_vem_sem_data(self):
        esc, _ = self.ids(["Manifesto\t1\t2026-11-27T00:00:00Z\ttrue", "Manifesto\t3\t\ttrue",
                           "Manifesto\t2\t2026-11-26T00:07:30Z\tfalse"])
        self.assertEqual(esc, {"Manifesto": 2})

    def test_mesma_data_vence_o_maior_id_em_qualquer_ordem(self):
        for linhas in (["A\t3\t2026-11-26T00:00:00Z\tfalse", "A\t9\t2026-11-26T00:00:00Z\tfalse"],
                       ["A\t9\t2026-11-26T00:00:00Z\tfalse", "A\t3\t2026-11-26T00:00:00Z\tfalse"]):
            self.assertEqual(self.ids(linhas)[0], {"A": 9})

    def test_digest_acompanha_o_escolhido(self):
        esc, _ = self.b.escolher(["M\t1\t2026-11-25T00:00:00Z\tfalse\tsha256:aa",
                                  "M\t2\t2026-11-26T00:00:00Z\tfalse\tsha256:bb"])
        self.assertEqual(esc, {"M": (2, "sha256:bb")})

    def test_linha_malformada_para(self):
        for ruim in ["Manifesto\t5", "Manifesto\tx\t2026-11-26T00:07:30Z\tfalse",
                     "\t5\t2026-11-26T00:07:30Z\tfalse", "Manifesto\t5\t\tfalse"]:
            with self.assertRaises(ValueError, msg=ruim):
                self.b.escolher([ruim])

    def test_zip_com_caminho_para_fora_e_recusado(self):
        for ruim in ("../fora.txt", "../" + "x" + "-irmao/fora.txt"):
            d = tempfile.mkdtemp(prefix="testar_zip_")
            try:
                with self.assertRaises(ValueError, msg=ruim):
                    self.b.extrair(_zip({ruim.replace("x-irmao", os.path.basename(d) + "-irmao"): "x"}), d)
                self.assertEqual(os.listdir(d), [])
            finally:
                shutil.rmtree(d, ignore_errors=True)
                shutil.rmtree(d + "-irmao", ignore_errors=True)

    def test_nome_com_acento_sem_o_sinal_utf8(self):
        # Um zip com o nome em UTF-8 SEM o sinal (bit 11): o zipfile leria como cp437 ("relat├│rio.txt").
        nome = "relatório.txt"
        provisorio = "relatXXrio.txt"
        self.assertEqual(len(provisorio.encode()), len(nome.encode()))
        dados = _zip({provisorio: "x"}).replace(provisorio.encode(), nome.encode())
        import io
        import zipfile
        with zipfile.ZipFile(io.BytesIO(dados)) as z:
            self.assertFalse(z.infolist()[0].flag_bits & 0x800, "o zip do teste não pode ter o sinal UTF-8")
        d = tempfile.mkdtemp(prefix="testar_zip_")
        try:
            self.b.extrair(dados, d)
            self.assertEqual(os.listdir(d), [nome])
        finally:
            shutil.rmtree(d, ignore_errors=True)


class BaixarArtefatosMain(unittest.TestCase):
    """T031 (R15-M1): o main() de verdade, com um `gh` falso no PATH."""

    def setUp(self):
        import hashlib
        self.d = tempfile.mkdtemp(prefix="testar_baixar_")
        os.makedirs(os.path.join(self.d, "bin"))
        os.makedirs(os.path.join(self.d, "zips"))
        gh = os.path.join(self.d, "bin", "gh")
        with open(gh, "w", encoding="utf-8") as f:
            f.write(GH_FALSO)
        os.chmod(gh, 0o755)
        velho = _zip({"MANIFESTO.json": '{"aprovado": false}'})
        novo = _zip({"MANIFESTO.json": '{"aprovado": true}', "NOTAS.md": "n"})
        telas = _zip({"telas.txt": "ok", "fotos/a/1.png": "png"})
        self.zips = {"900": velho, "100": novo, "50": telas}
        for ident, dados in self.zips.items():
            with open(os.path.join(self.d, "zips", ident + ".zip"), "wb") as f:
                f.write(dados)
        dig = {k: "sha256:" + hashlib.sha256(v).hexdigest() for k, v in self.zips.items()}
        self.cfg = {"log": os.path.join(self.d, "chamadas.log"), "zips": os.path.join(self.d, "zips"),
                    "execucao": "777", "lista": (
                        f"Manifesto\t900\t2026-11-25T23:44:59Z\tfalse\t{dig['900']}\n"
                        f"Manifesto\t100\t2026-11-26T00:07:30Z\tfalse\t{dig['100']}\n"
                        f"Telas-Linux-shard-3\t50\t2026-11-26T00:07:06Z\tfalse\t{dig['50']}\n")}
        self.destino = os.path.join(self.d, "artefatos")

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def rodar(self, *args, execucao_env="777", tempo="600"):
        cfg = os.path.join(self.d, "cfg.json")
        with open(cfg, "w", encoding="utf-8") as f:
            json.dump(self.cfg, f)
        env = dict(os.environ, PATH=os.path.join(self.d, "bin") + os.pathsep + os.environ["PATH"],
                   GH_FALSO_CFG=cfg, GITHUB_REPOSITORY="dono/repo", GITHUB_RUN_ID=execucao_env,
                   BAIXAR_ARTEFATOS_ESPERA="0", BAIXAR_ARTEFATOS_TEMPO=tempo)
        return subprocess.run([sys.executable, "-I", os.path.join(AQUI, "baixar_artefatos.py"), self.destino, *args],
                              capture_output=True, text=True, env=env)

    def test_baixa_o_manifesto_novo_e_a_pasta_de_cada_nome(self):
        r = self.rodar()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        with open(os.path.join(self.destino, "Manifesto", "MANIFESTO.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f), {"aprovado": True})
        self.assertTrue(os.path.isfile(os.path.join(self.destino, "Telas-Linux-shard-3", "fotos", "a", "1.png")))
        self.assertEqual(sorted(os.listdir(self.destino)), ["Manifesto", "Telas-Linux-shard-3"])
        with open(self.cfg["log"], encoding="utf-8") as f:
            chamadas = f.read()
        self.assertIn("--paginate repos/dono/repo/actions/runs/777/artifacts", chamadas)
        self.assertNotIn("artifacts/900/zip", chamadas)
        self.assertIn("deixados de lado", r.stdout)

    def test_um_nome_de_outra_execucao_direto_na_pasta(self):
        self.cfg["execucao"] = "555"
        r = self.rodar("--nome", "Manifesto", "--execucao", "555")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(sorted(os.listdir(self.destino)), ["MANIFESTO.json", "NOTAS.md"])

    def test_um_nome_com_outro_nome_repetido_na_execucao(self):
        # R16-B1: o shard 3 repetido (como num "Re-run failed jobs") não atrapalha baixar só o Manifesto.
        self.cfg["lista"] += "Telas-Linux-shard-3\t49\t2026-11-25T23:00:00Z\tfalse\t\n"
        r = self.rodar("--nome", "Manifesto")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(sorted(os.listdir(self.destino)), ["MANIFESTO.json", "NOTAS.md"])

    def test_download_travado_vira_falha_e_tenta_de_novo(self):
        # R16-B4: uma chamada do gh que não termina conta como falha (sem prender o job por horas).
        self.cfg["dormir"] = 5
        r = self.rodar("--nome", "Manifesto", tempo="0.5")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("passou de 0 s sem terminar", r.stdout)

    def test_execucao_vazia_e_a_atual(self):
        r = self.rodar("--nome", "Manifesto", "--execucao", "")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_nome_que_nao_existe_falha(self):
        r = self.rodar("--nome", "Rustinho-Linux")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("não tem o artefato 'Rustinho-Linux'", r.stdout)

    def test_digest_errado_falha(self):
        self.cfg["lista"] = self.cfg["lista"].replace("Manifesto\t100\t2026-11-26T00:07:30Z\tfalse\tsha256:",
                                                      "Manifesto\t100\t2026-11-26T00:07:30Z\tfalse\tsha256:0")
        r = self.rodar()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("não bate com o digest", r.stdout)

    def test_lista_vazia_falha(self):
        self.cfg["lista"] = ""
        r = self.rodar()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("nenhum artefato", r.stdout)

    def test_erro_do_gh_aparece_e_falha(self):
        self.cfg["falhar"] = True
        r = self.rodar()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("HTTP 403", r.stdout)
        with open(self.cfg["log"], encoding="utf-8") as f:
            self.assertEqual(len(f.read().splitlines()), 3, "três tentativas")


class FormaT031(unittest.TestCase):
    """A regra 8 do conferir_portao.py (T031), no Portão, no rascunho e no manifesto."""

    PASTA = FormaDaChave.PASTA
    setUp, tearDown, conferir, reprova_com = (FormaDaChave.setUp, FormaDaChave.tearDown, FormaDaChave.conferir,
                                              FormaDaChave.reprova_com)
    ONDE = (("ci.yml", "portao"), ("ci.yml", "rascunho"), ("validar.yml", "manifesto"),
            ("verificar-pacotes.yml", "windows"), ("verificar-pacotes.yml", "linux"))

    def mexer(self, arq, job, f):
        import yaml
        caminho = os.path.join(self.raiz, arq)
        with open(caminho, encoding="utf-8") as fh:
            w = yaml.safe_load(fh)
        f(w, w["jobs"][job])
        with open(caminho, "w", encoding="utf-8") as fh:
            yaml.safe_dump(w, fh, allow_unicode=True, sort_keys=False)

    @staticmethod
    def passo(job):
        return next(p for p in job["steps"] if "baixar_artefatos.py" in str(p.get("run", "")))

    def test_os_workflows_do_projeto_passam(self):
        r = self.conferir()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def cada(self, f, trecho):
        for arq, job in self.ONDE:
            with self.subTest(job=job):
                self.tearDown()
                self.setUp()
                self.mexer(arq, job, f)
                self.reprova_com(trecho.format(arq=arq, job=job))

    def test_sem_o_passo_reprova(self):
        self.cada(lambda w, j: j["steps"].remove(self.passo(j)),
                  "{arq}: o {job} não baixa os artefatos pelo baixar_artefatos.py")

    def test_qualquer_download_artifact_reprova(self):
        for com in ({"path": "x"}, {"name": "Manifesto", "path": "x"}):
            self.cada(lambda w, j: j["steps"].append({"uses": "actions/download-artifact@v8", "with": com}),
                      "{arq}: o {job} baixa artefato pelo download-artifact")

    def test_actions_write_reprova(self):
        def f(w, j):
            w["permissions"] = {"contents": "read", "actions": "write"}
            if "permissions" in j:
                j["permissions"] = {"contents": "write", "actions": "write"}
        self.cada(f, "{arq}: o {job} não pode ler a lista de artefatos")

    def test_permissao_do_job_sem_actions_reprova(self):
        def f(w, j):
            j["permissions"] = {"contents": "read"}
        self.cada(f, "{arq}: o {job} não pode ler a lista de artefatos")

    def test_verificacao_sem_bash_reprova(self):
        for arq, job in self.ONDE[3:]:
            with self.subTest(job=job):
                self.tearDown()
                self.setUp()
                self.mexer(arq, job, lambda w, j: self.passo(j).pop("shell"))
                self.reprova_com(f"{arq}: o passo do baixar_artefatos.py do {job} não roda em bash")

    def test_windows_sem_utf8_reprova(self):
        self.mexer("verificar-pacotes.yml", "windows", lambda w, j: self.passo(j)["env"].pop("PYTHONUTF8"))
        self.reprova_com("verificar-pacotes.yml: o passo do baixar_artefatos.py do windows não tem PYTHONUTF8")

    def test_verificacao_sem_a_execucao_indicada_reprova(self):
        for arq, job in self.ONDE[3:]:
            with self.subTest(job=job):
                self.tearDown()
                self.setUp()
                self.mexer(arq, job, lambda w, j: self.passo(j)["env"].pop("EXECUCAO"))
                self.reprova_com(f"{arq}: o passo do baixar_artefatos.py do {job} não passa a execução indicada")

    def test_chamada_neutralizada_reprova(self):
        for troca in ("python3 .github/scripts/baixar_artefatos.py artefatos || true",
                      "echo baixar_artefatos.py", "python3 .github/scripts/baixar_artefatos.py outra"):
            self.cada(lambda w, j: self.passo(j).update(run=troca),
                      "{arq}: o passo do baixar_artefatos.py do {job} não é a chamada exata")

    def test_if_ou_continue_on_error_reprova(self):
        for chave, valor in (("if", False), ("continue-on-error", True)):
            self.cada(lambda w, j: self.passo(j).update({chave: valor}),
                      "{arq}: o passo do baixar_artefatos.py do {job} tem if ou continue-on-error")

    def test_sem_token_reprova(self):
        self.cada(lambda w, j: self.passo(j).pop("env"),
                  "{arq}: o passo do baixar_artefatos.py do {job} não tem GH_TOKEN")

    def test_usar_artefatos_antes_de_baixar_reprova(self):
        def f(w, j):
            p = self.passo(j)
            j["steps"].remove(p)
            j["steps"].append(p)
        for arq, job in self.ONDE:
            with self.subTest(job=job):
                self.tearDown()
                self.setUp()
                self.mexer(arq, job, f)
                self.reprova_com(f"{arq}: o {job} usa os artefatos antes de baixá-los")

    def test_sem_actions_read_reprova(self):
        def f(w, j):
            w["permissions"] = {"contents": "read"}
            if "permissions" in j:
                j["permissions"] = {"contents": "write"}
        self.cada(f, "{arq}: o {job} não pode ler a lista de artefatos")


if __name__ == "__main__":
    unittest.main(verbosity=2)
