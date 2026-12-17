MANIFESTO = {'app/icone/tema019-lua-dely-1x.png': (160, 160), 'app/icone/tema019-lua-dely-2x.png': (320, 320), 'app/icone/tema019-lua-cerejeira-1x.png': (160, 160), 'app/icone/tema019-lua-cerejeira-2x.png': (320, 320), 'app/icone/tema019-ramo-1x.png': (320, 92), 'app/icone/tema019-ramo-2x.png': (640, 184), 'app/icone/tema019-lua-florida-1x.png': (300, 260), 'app/icone/tema019-lua-florida-2x.png': (600, 520), 'app/icone/tema019-estrelas-1x.png': (104, 52), 'app/icone/tema019-estrelas-2x.png': (208, 104), 'app/icone/tema019-petala-1x.png': (36, 44), 'app/icone/tema019-petala-2x.png': (72, 88), 'app/icone/tema019-marca-dely-1x.png': (280, 280), 'app/icone/tema019-marca-dely-2x.png': (560, 560), 'app/icone/tema019-emblema-dely-1x.png': (44, 44), 'app/icone/tema019-emblema-dely-2x.png': (88, 88), 'app/icone/tema019-emblema-cerejeira-1x.png': (44, 44), 'app/icone/tema019-emblema-cerejeira-2x.png': (88, 88)}

"""Carrega a arte T019 em uma cena QtQuick isolada."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from PIL import Image

QML = """
import QtQuick
import QtTest

TestCase {
    id: teste
    name: "Arte019"
    width: 360
    height: 360
    visible: true
    when: windowShown
    Component {
        id: modelo
        Image { anchors.centerIn: parent; asynchronous: false }
    }

    function test_imagem_data() { return __LINHAS__ }

    function test_imagem(linha) {
        const imagem = createTemporaryObject(modelo, teste, {source: linha.url})
        verify(imagem !== null, "T019_COMPONENTE " + linha.tag)
        compare(imagem.status, Image.Ready, "T019_IMAGE_READY " + linha.tag)
        compare(imagem.sourceSize.width, linha.w, "T019_LARGURA " + linha.tag)
        compare(imagem.sourceSize.height, linha.h, "T019_ALTURA " + linha.tag)
    }
}
"""


def main():
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    erros = 0
    linhas = []
    for nome, tamanho in MANIFESTO.items():
        arquivo = raiz / nome
        tag = arquivo.stem
        linhas.append(dict(tag=tag, url=arquivo.as_uri(), w=tamanho[0], h=tamanho[1]))
        if not arquivo.is_file():
            print("T019_PNG AUSENTE", tag, flush=True)
            erros += 1
            continue
        try:
            with Image.open(arquivo) as imagem:
                if imagem.format != "PNG" or imagem.mode != "RGBA" or imagem.size != tamanho:
                    print("T019_PNG FORMATO", tag, flush=True)
                    erros += 1
                    continue
                hist = imagem.getchannel("A").histogram()
        except (OSError, ValueError) as erro:
            print("T019_PNG LEITURA", tag, type(erro).__name__, flush=True)
            erros += 1
            continue
        total = tamanho[0] * tamanho[1]
        if hist[0] < total * .01 or sum(hist[16:]) < total * .01:
            print("T019_PNG ALFA", tag, flush=True)
            erros += 1
        else:
            print("T019_PNG OK", tag, flush=True)

    runner = os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
               QML_DISABLE_DISK_CACHE="1", QT_SCALE_FACTOR="1")
    with TemporaryDirectory(prefix="rustinho-t019-arte-") as tmp:
        fonte = Path(tmp) / "tst_arte.qml"
        fonte.write_text(QML.replace("__LINHAS__", json.dumps(linhas)), encoding="utf-8")
        r = subprocess.run([runner, "-input", str(fonte)], env=env, timeout=90)
    return int(bool(erros or r.returncode))


if __name__ == "__main__":
    raise SystemExit(main())
