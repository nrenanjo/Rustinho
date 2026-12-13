// T023 (016, D17, D35, D56, D57): o cartão do código de recuperação, desenhado em C++ com QPainter (a imagem do
// "Print"). A T024 chama `rustinho_desenhar_cartao` e grava a imagem no destino escolhido; aqui não se grava nada.
#pragma once

#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtGui/QImage>

#ifdef RUSTINHO_BUILD_DE_TESTE
#include <QtCore/QList>
#include <QtCore/QRectF>
#endif

// O que o cartão mostra. Tudo vem do `codigo_de_recuperacao_ver` do núcleo (T022) e vive só na memória.
struct DadosDoCartao {
    QString codigo;     // "XXXX-XXXX-XXXX-XXXX-XXXX", exatamente como o `ver` devolve (sem espaço em volta)
    QStringList matriz; // os módulos do QR: uma linha de '0' e '1' por linha, com a zona quieta; '1' = escuro
    QString loja;
    QString computador; // o nome do topo da tela inicial; vazio = só a loja
    QString geradoEm;   // "AAAA-MM-DD HH:MM", hora local (o núcleo dá)
};

constexpr int LARGURA_DO_CARTAO = 2400;
constexpr int ALTURA_DO_CARTAO = 1500;

// Desenha o cartão de 2400 × 1500. Função pura: os mesmos dados dão os mesmos bytes (sem sorteio e sem relógio).
// Devolve uma imagem VAZIA (isNull) se faltar uma fonte embutida ou ela resolver para outra família, se faltar a imagem
// da marca nos recursos, se o código, a matriz ou a data vierem fora do formato. Precisa do QGuiApplication já criado.
QImage rustinho_desenhar_cartao(const DadosDoCartao& dados);

// "AAAA-MM-DD HH:MM" → "GERADO EM 1 DE MARÇO DE 2027 · 00:07" (o dia sem zero, o mês por extenso, fixo em português,
// sem QLocale). Vazio se o formato não bate ou a data não existe.
QString rustinho_cartao_gerado_em(const QString& geradoEm);

#ifdef RUSTINHO_BUILD_DE_TESTE
// SÓ NO BUILD DE TESTE (`--features build-de-teste`, que define RUSTINHO_BUILD_DE_TESTE): o plano do desenho, que o
// roteiro `app/testes/telas_t023_cartao.py` confere sem OCR. O programa da loja não tem o plano.
struct ItemDoPlano {
    QString id;        // "titulo", "nomes", "loja", "computador", "codigo", "hifen_1"..., "qr", "selo_...", "gerado"
    QString tipo;      // "texto", "qr", "caixa", "selo", "marca"
    QString texto;     // o texto desenhado (no "qr", o lado do módulo em px; vazio nas outras peças sem texto)
    QString fonte;     // família e peso ("Edu NSW ACT Cursive 400"), vazio nas peças sem texto
    QString cor;       // "#rrggbb" da tinta (no degradê, "#aaaaaa>#bbbbbb"); nas peças, a cor da borda ou do fundo
    QRectF caixa;      // onde a peça ficou (a tinta, nos textos), em pixels do cartão
    qreal px = 0;      // o tamanho da letra
    qreal base = -1;   // a linha de base do texto (-1 nas peças)
    qreal avanco = -1; // a largura tipográfica do texto (horizontalAdvance), -1 nas peças
};
using PlanoDoCartao = QList<ItemDoPlano>;

// O mesmo desenho, anotando cada peça em `plano` (só se a imagem sair).
QImage rustinho_desenhar_cartao_com_plano(const DadosDoCartao& dados, PlanoDoCartao* plano);
#endif
