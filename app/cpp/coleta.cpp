#include "rustinho/cpp/coleta.h"

#include <QtCore/QByteArray>

// No Qt 6.8 a limpeza anda em etapas com prazo de 5 ms. Se o computador para o programa logo que uma limpeza começa, o
// prazo vence antes do primeiro passo, ela fica "em andamento" sem ter nascido, e abrir uma tela nessa hora derruba o
// Rustinho (Qt cdbacb7b, consertado só depois do 6.8.6). Com um prazo de uma hora isso não acontece.
//
// Não usar 0 (sem prazo): no 6.8.3 esse modo derruba o programa por outro caminho (Qt 549983a2).
//
// Pelo qputenv, e não pelo std::env::set_var: no Windows o Qt lê a cópia do ambiente que é da biblioteca de C, e o
// set_var do Rust só muda a do sistema.
void rustinho_preparar_coleta()
{
#if QT_VERSION < QT_VERSION_CHECK(6, 12, 0)
    qputenv("QV4_GC_TIMELIMIT", "3600000");
#endif
}
