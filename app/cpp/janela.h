// Coisas da janela que o QML não faz sozinho.
#pragma once

// Ícone do Rustinho na barra de tarefas e no alt+tab.
void rustinho_preparar_janela();

// Sem placa de vídeo que responda, a janela é desenhada pelo processador. true = trocou agora. Antes da primeira janela.
bool rustinho_desenhar_sem_placa();

#include <QtCore/QString>

// Arquivo escolhido na janela de arquivos → caminho comum. No Android, os
// arquivos vêm como "content://..." e são copiados para a pasta do app.
QString rustinho_arquivo_local(const QString& endereco);

// Identificador do computador (veja janela.cpp). Vazio se o sistema não informa.
QString rustinho_identidade_do_computador();

// Preferência de acessibilidade "movimento reduzido" do sistema operacional (P6 / MG-8).
bool rustinho_movimento_reduzido_sistema();
