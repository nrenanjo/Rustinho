// Impressão: transforma o HTML montado pelo núcleo em PDF A4 e abre o
// arquivo no visualizador do sistema (de onde se imprime com Ctrl+P).
#pragma once

#include <QtCore/QString>
#include <functional>

QByteArray rustinho_gerar_pdf(const QString& html, const QString& caminho);
QByteArray rustinho_pdf_de_etiquetas(const QString& json);
bool rustinho_abrir_arquivo(const QString& caminho);
int rustinho_enviar_pdf(const QByteArray& pdf, int esperaMs, const std::function<bool(int)>& vigente);
// Etiquetas de preço: desenha as folhas A4 descritas no JSON (montado pelo núcleo).
bool rustinho_gerar_etiquetas(const QString& json, const QString& caminho);
// Impressão direta na impressora padrão, sem abrir o PDF (só no Windows;
// nos outros devolve false e o Linux usa o "lp").
bool rustinho_imprimir_html(const QString& html);
bool rustinho_imprimir_etiquetas(const QString& json);
