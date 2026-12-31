#!/usr/bin/env python3
"""As barras da etiqueta, impressas direto, têm larguras que são múltiplos exatos da barra mais fina.

A impressora só tem pontos inteiros: com a barra fina em 1,95 ponto, uma sai com 2 e a seguinte com 1. O PDF guarda as
frações e fica como estava. Aqui o `medirBarras` do programa (app/cpp/barras.h) mede as etiquetas que o Rustinho imprime.

Uso: python3 app/testes/estatico_barras_na_impressora.py [raiz]
"""
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()

PROVA = r"""
#include "barras.h"
#include <cstdio>

// As larguras, em pontos, de cada barra fina depois de cada borda cair no ponto mais perto.
static bool todasIguais(const MedidaDasBarras& m, int n)
{
    for (int i = 0; i < n; ++i)
        if (std::round(m.inicio + (i + 1) * m.modulo) - std::round(m.inicio + i * m.modulo) != std::round(m.modulo))
            return false;
    return true;
}

int main()
{
    int erros = 0, tortas = 0;
    // 65 (38,1 mm), 33 (63,5 mm) e 14 (99,1 mm) por folha; do EAN (95 barras finas) a um código comprido (211).
    for (double mm : {38.1, 63.5, 99.1})
        for (int n : {95, 123, 156, 211})
            for (int dpi : {300, 600, 1200}) {
                const double pontos = dpi / 25.4, etiqueta = mm * pontos, centro = 7.3 * pontos + etiqueta / 2;
                const MedidaDasBarras papel = medirBarras(centro, etiqueta, n, pontos, true);
                const MedidaDasBarras pdf = medirBarras(centro, etiqueta, n, pontos, false);
                const double folga = papel.inicio - (centro - etiqueta / 2);
                if (!todasIguais(papel, n) || papel.modulo < 1 || papel.modulo > 0.33 * pontos || folga < 5 * papel.modulo) {
                    std::printf("%.1f mm, %d barras, %d pontos: barra de %.2f, folga de %.1f\n", mm, n, dpi, papel.modulo, folga);
                    ++erros;
                }
                if (pdf.modulo != std::min(0.33 * pontos, etiqueta / (n + 20.0)) || std::abs(pdf.inicio + pdf.modulo * n / 2 - centro) > 1e-6)
                    ++erros, std::puts("o PDF mudou de medida");
                tortas += !todasIguais(pdf, n);
            }
    // Sem a conta da impressora, a medida do PDF sairia torta no papel: é o que a prova precisa enxergar.
    if (!tortas)
        ++erros, std::puts("a prova não enxerga barras de larguras diferentes");
    return erros != 0;
}
"""


def principal():
    erros = []
    fonte = (RAIZ / "app/cpp/pdf.cpp").read_text(encoding="utf-8")
    if "p.paintEngine()->type() != QPaintEngine::Pdf" not in fonte or "medirBarras(" not in fonte:
        erros.append("o pdf.cpp não mede as barras pelo aparelho em que desenha")
    with TemporaryDirectory(prefix="barras-") as tmp:
        tmp = Path(tmp)
        (tmp / "prova.cpp").write_text(PROVA, encoding="utf-8")
        subprocess.run(["c++", "-std=c++17", "-Wall", str(tmp / "prova.cpp"), "-I", str(RAIZ / "app/cpp"), "-o", str(tmp / "prova")],
                       check=True, timeout=100)
        r = subprocess.run([str(tmp / "prova")], capture_output=True, text=True, timeout=30)
        if r.returncode:
            erros.append(r.stdout.strip() or "a prova caiu")
    print("\n".join(erros) if erros else "RESULTADO: APROVADO")
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(principal())
