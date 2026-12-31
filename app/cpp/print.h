// T024 (016, D17, D18, D31): o "Print" do código de recuperação. A ponte (`app/src/ponte.rs`) só chama isto depois
// que a pessoa escolheu o destino no diálogo nativo de salvar e o destino passou pelos avisos (D31).
#pragma once

#include <cstdint>
#include <cstddef>

#include <QtCore/QString>
#include <QtCore/QByteArray>

bool rustinho_salvar_pdf(const QString& caminho, const QByteArray& pdf);
bool rustinho_nomear_pdf(const QString& temporario, const QString& destino);
#ifdef Q_OS_WIN
bool rustinho_mesmo_arquivo(std::size_t antes, std::size_t agora);
#else
bool rustinho_pdf_inalterado(std::int32_t fd, std::uint64_t tamanho, std::int64_t segundos, std::int64_t nanos,
                             std::int64_t mudanca, std::int64_t mudancaNanos);
#endif

#include "rust/cxx.h"

#ifndef Q_OS_WIN
#include "rustinho/cpp/pdf.h"
struct SessaoPdf;
bool rustinho_impressao_vigente(SessaoPdf& sessao, int restanteMs) noexcept;
inline int rustinho_enviar_verificado(const QByteArray& pdf, int esperaMs, SessaoPdf& sessao)
{
    return rustinho_enviar_pdf(pdf, esperaMs, [&sessao](int restante) {
        return rustinho_impressao_vigente(sessao, restante);
    });
}
#endif

// Os resultados de `rustinho_salvar_cartao`. O 1 é da ponte: o caminho não serve (relativo ou de rede), nada foi gerado.
constexpr int PRINT_GRAVOU = 0;
constexpr int PRINT_DESENHO_RECUSADO = 2; // dados fora do formato ou fonte/marca faltando: nada foi gravado
constexpr int PRINT_GRANDE_DEMAIS = 3;    // o PNG passou do teto de 8 MiB (T5-2): nada foi gravado
constexpr int PRINT_NAO_GRAVOU = 4;       // o sistema recusou a gravação: nenhum arquivo novo, o antigo fica igual
constexpr int PRINT_CONFERIR = 6;          // o sistema não confirmou a limpeza ou a reversão de uma troca

// O teto do PNG (T5-2): o cartão de 2400 × 1500 do mockup tem perto de 2,6 MB.
constexpr qint64 PRINT_TETO_DO_PNG = 8 * 1024 * 1024;

// Desenha o cartão com os dados (o JSON do `codigo_de_recuperacao_ver`: {codigo, matriz, loja, computador, geradoEm},
// em UTF-8; quem chama os guarda e os apaga) e grava o PNG em `caminho`, o do `Lugar` conferido (print.rs): a pasta
// segura e o nome, já sem links. Vazio = a pasta escolhida não abriu: nada é gravado.
// - R7: se, na hora de gravar, o nome virou um link para outro lugar, nada é gravado (PRINT_NAO_GRAVOU);
// - o PNG é gerado na memória e gravado por QSaveFile (um irmão na mesma pasta, trocado de uma vez pelo nome final);
//   se uma alteração concorrente impedir desfazer a troca, preservar os arquivos e avisar para conferir;
// - fora do Windows, a permissão é 0600 (só o dono), posta de forma explícita, também ao sobrescrever um PNG 0644;
// - a imagem e os bytes são zerados no fim, deu certo ou não.
// Precisa do QGuiApplication já criado. Roda fora da linha da janela (R2.8): só desenha em QImage.
struct PedidoCartao;
struct EntregaDoCartao;
bool rustinho_liberar_cartao(PedidoCartao& pedido) noexcept;
bool rustinho_publicar_cartao(PedidoCartao& pedido, const EntregaDoCartao& entrega) noexcept;
bool rustinho_entregar_e_esperar(const EntregaDoCartao& entrega);
int rustinho_salvar_cartao(const QString& caminho, rust::Slice<const std::uint8_t> dados, PedidoCartao& pedido);
int rustinho_receber_png();
bool rustinho_aceitar_pdf();
void rustinho_sair_ja(std::int32_t codigo);

// D18 (S-17): no Windows, liga ou desliga a marca WDA_EXCLUDEFROMCAPTURE nas janelas do programa (as capturas que
// respeitam a marca veem a janela preta). Liga quando a janelinha do código abre e desliga quando ela fecha. Nos
// outros sistemas não faz nada. Se a chamada falhar, nada muda. Devolve se a marca ficou como pedido.
bool rustinho_excluir_da_captura(bool ligar);
