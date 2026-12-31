// As medidas das barras da etiqueta. Separado do desenho para se provar sem o Qt.
#pragma once

#include <algorithm>
#include <cmath>

struct MedidaDasBarras {
    double modulo; // a largura da barra mais fina, em pontos do papel
    double inicio; // onde começa a primeira barra
};

// `etiqueta` é a largura da etiqueta em pontos, `centro` o meio dela e `n` quantas barras finas o código tem.
// O PDF guarda as frações de ponto. Na impressora, cada borda cairia no ponto mais perto e barras iguais sairiam com
// larguras diferentes, o que o leitor pode recusar: ali a barra fina tem um número inteiro de pontos.
inline MedidaDasBarras medirBarras(double centro, double etiqueta, int n, double pontosPorMm, bool naImpressora)
{
    const double maior = 0.33 * pontosPorMm;
    if (!naImpressora) {
        // A faixa em branco de dez barras finas de cada lado já fica dentro da etiqueta.
        const double modulo = std::min(maior, etiqueta / (n + 20.0));
        return {modulo, centro - modulo * n / 2.0};
    }
    const double modulo = std::max(1.0, std::floor(std::min(maior, etiqueta / (n + 12.0))));
    return {modulo, std::round(centro - modulo * n / 2.0)};
}
