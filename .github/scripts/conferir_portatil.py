"""Confere o ZIP pronto, antes de registrar seu resumo e enviá-lo à CI."""
import hashlib
import os
from pathlib import Path
import sys
import zipfile


def conferir(arquivo):
    raiz = arquivo.stem + "/"
    with zipfile.ZipFile(arquivo) as z:
        nomes = {}
        for item in z.infolist():
            nome = item.filename.replace("\\", "/")
            if not nome.startswith(raiz) or ".." in nome.split("/") or nome.casefold() in nomes:
                raise ValueError("pasta errada ou caminho repetido no ZIP")
            nomes[nome.casefold()] = item
            if nome.casefold().startswith(raiz.casefold() + "dados/") and not nome.endswith("/"):
                raise ValueError("a pasta de dados contém arquivos")
        def entrada(nome):
            return nomes[(raiz + nome).casefold()]

        if entrada("rustinho.exe").file_size == 0:
            raise ValueError("executável vazio")
        with z.open(entrada("laya.bin")) as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != os.environ["LAYA_SHA256"]:
                raise ValueError("modelo do Laya diferente do esperado")
        for nome, origem in (("LICENCA-LAYA.txt", "instalador/laya/LICENCA-LAYA.txt"), ("LICENCA.txt", "LICENSE"),
                             ("rustinho-portatil.txt", "instalador/portatil/rustinho-portatil.txt"),
                             ("LEIA-ME.txt", "instalador/portatil/LEIA-ME.txt")):
            texto = z.read(entrada(nome)).decode("utf-8-sig").replace("\r\n", "\n")
            if texto != Path(origem).read_text(encoding="utf-8-sig"):
                raise ValueError(f"{nome} diferente do original")


if __name__ == "__main__":
    try:
        conferir(Path(sys.argv[1]))
    except (KeyError, OSError, ValueError, zipfile.BadZipFile) as e:
        sys.exit(f"ZIP portátil recusado: {e}")
    print("ZIP portátil conferido, com Laya e licenças, sem dados da loja")
