// T024 (016, D17, D18, D31): o "Print" do código de recuperação. A ponte (`app/src/ponte.rs`) só chama isto depois
// que a pessoa escolheu o destino no diálogo nativo de salvar e o destino passou pelos avisos (D31).
#pragma once

#include <QtCore/QString>

// Os resultados de `rustinho_salvar_cartao`.
constexpr int PRINT_GRAVOU = 0;
constexpr int PRINT_CAMINHO_INVALIDO = 1; // vazio, relativo ou de rede: nada foi gerado
constexpr int PRINT_DESENHO_RECUSADO = 2; // dados fora do formato ou fonte/marca faltando: nada foi gravado
constexpr int PRINT_GRANDE_DEMAIS = 3;    // o PNG passou do teto de 8 MiB (T5-2): nada foi gravado
constexpr int PRINT_NAO_GRAVOU = 4;       // o sistema recusou a gravação: nenhum arquivo novo, o antigo fica igual

// O teto do PNG (T5-2): o cartão de 2400 × 1500 do mockup tem perto de 2,6 MB.
constexpr qint64 PRINT_TETO_DO_PNG = 8 * 1024 * 1024;

// Desenha o cartão com os dados (o JSON do `codigo_de_recuperacao_ver`: {codigo, matriz, loja, computador, geradoEm})
// e grava o PNG em `caminho` (caminho local absoluto, já convertido da URL do diálogo):
// - o PNG é gerado na memória e gravado por QSaveFile (um irmão na mesma pasta, trocado de uma vez pelo nome final);
//   numa falha, o irmão é apagado e um arquivo antigo de mesmo nome fica intacto;
// - fora do Windows, a permissão é 0600 (só o dono), posta de forma explícita, também ao sobrescrever um PNG 0644;
// - a imagem e os bytes são zerados no fim, deu certo ou não.
// Precisa do QGuiApplication já criado.
int rustinho_salvar_cartao(const QString& caminho, const QString& dados);

// D18 (S-17): no Windows, liga ou desliga a marca WDA_EXCLUDEFROMCAPTURE nas janelas do programa (as capturas que
// respeitam a marca veem a janela preta). Liga quando a janelinha do código abre e desliga quando ela fecha. Nos
// outros sistemas não faz nada. Se a chamada falhar, nada muda. Devolve se a marca ficou como pedido.
bool rustinho_excluir_da_captura(bool ligar);
