import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

TESTE_QML = '''
import QtQuick
import QtTest

TestCase {
    name: "Paletas019"
    property QtObject paleta
    readonly property var ids: ["dely", "dely-noite", "cerejeira", "cerejeira-noite"]

    function initTestCase() {
        const fonte = Qt.createComponent(Qt.resolvedUrl("Paleta019.qml"))
        verify(fonte.status === Component.Ready, "T019_FONTE: " + fonte.errorString())
        paleta = fonte.createObject(this)
        verify(paleta !== null, "T019_COMPONENTE")
        compare(Object.keys(paleta.modos).sort().join(","), ids.slice().sort().join(","))
    }

    function luz(hex) {
        if (typeof hex !== "string" || !/^#[0-9a-f]{6}$/i.test(hex))
            return NaN
        const canais = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
        const [r, g, b] = canais.map(v => v <= 0.04045 ? v / 12.92
                                                       : Math.pow((v + 0.055) / 1.055, 2.4))
        return r * 0.2126 + g * 0.7152 + b * 0.0722
    }

    function razao(a, b) {
        const x = luz(a)
        const y = luz(b)
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
    }

    function exigir(modo, papel, a, b, minimo) {
        const r = razao(a, b)
        verify(r >= minimo, "T019_CONTRASTE " + modo + " " + papel + " " + r)
    }

    function test_contraste_data() {
        return ids.map(modo => ({ tag: modo, modo: modo }))
    }

    function test_contraste(d) {
        const m = d.modo
        const p = paleta.modos[m]
        for (const sup of ["fundo", "painel", "campo", "zebra", "cabecalho", "selecao", "cartao", "cartaoDestaque"]) {
            exigir(m, "texto/" + sup, paleta.tintaNo(m, p[sup]), p[sup], 4.5)
            for (const estado of ["erro", "atencao", "pronto", "info"])
                exigir(m, estado + "/" + sup, p[estado], p[sup], 4.5)
            for (const papel of ["borda", "foco", "acao"])
                exigir(m, papel + "/" + sup, p[papel], p[sup], 3)
        }
        exigir(m, "texto/acao", paleta.tintaNo(m, p.acao), p.acao, 4.5)
        exigir(m, "texto/busca", paleta.tintaNo(m, p.busca), p.busca, 4.5)
        exigir(m, "dica/busca", p.dicaBusca, p.busca, 4.5)
        exigir(m, "icone/busca", p.iconeBusca, p.busca, 3)
        compare(paleta.tintaNo(m, p.busca), p.tintaClara)
        const noite = m.endsWith("-noite")
        compare(paleta.tintaNo(m, p.painel), noite ? p.tintaClara : p.tintaEscura)
        verify(noite ? luz(p.fundo) < 0.05 : luz(p.fundo) > 0.8)
        verify(p.painel !== p.zebra && p.cabecalho !== p.selecao)
    }
}
'''

raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
fonte = raiz / "app/base/Paleta019.qml"
runner = os.environ.get("RUSTINHO_QMLTESTRUNNER", "/usr/lib/qt6/bin/qmltestrunner")
with TemporaryDirectory(prefix="rustinho-t019-") as pasta:
    teste = Path(pasta) / "tst_paletas.qml"
    teste.write_text(TESTE_QML, encoding="utf-8")
    if fonte.is_file():
        (teste.parent / fonte.name).write_bytes(fonte.read_bytes())
    resultado = subprocess.run(
        [runner, "-input", str(teste)], timeout=90,
        env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
                 QML_DISABLE_DISK_CACHE="1"),
    )
raise SystemExit(resultado.returncode)
