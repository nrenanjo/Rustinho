# Identidade visual do Rustinho — ícone

**Fonte oficial desde a 0.9.20:** `identidade/rustinho-logo-perola-lua.png` (a pérola diante da lua rosa de borda dourada; enviada pelo dono em 12/12/2026, D57; SHA-256 `531b08fbae9911e4…`).
O arquivo nunca é alterado. Os ícones são gerados por `identidade/gerar_icones_logo.py`: limpa só o ruído da transparência, recorta no desenho, centraliza com 2% de folga e redimensiona (Lanczos). Para refazer tudo: `python3 identidade/gerar_icones_logo.py` (precisa do Pillow); para só conferir: `python3 identidade/gerar_icones_logo.py --conferir` (compara pixel a pixel e sai com erro se algo estiver diferente). A CI faz essa conferência em todo envio, pelo `app/testes/estatico_icones_logo.py` (testes soltos).

**Não rode os geradores antigos:** eles apagariam a logo nova. Ficam só como histórico: `gerar_icones_planeta.py` com `planeta-roxo-crescente.png` (0.9.18 e 0.9.19) e `gerar_icones.py` com `rustinho-icone-original.png` (a engrenagem da 0.9.17). O Android está suspenso: o gerador novo não escreve em `android/`, e os ícones do Android ficam como estão. O planeta da pílula do tema "Planeta Roxo" (`app/icone/planeta.png`) é a figura do tema, não a marca.

## Quem usa cada arquivo

| Plataforma | Arquivos | Usado por |
|---|---|---|
| **Todas** (janela do programa) | `app/icone/rustinho.png` (256 px) | embutido no programa pelo `app/build.rs` (`qrc_resources`) e aplicado em `app/cpp/janela.cpp` (`QGuiApplication::setWindowIcon`) — Linux, Windows e Android |
| **Linux** — atalhos, menu, barra de tarefas | `instalador/icones/hicolor/{16,22,24,32,48,64,128,256,512}/apps/rustinho.png`; `instalador/rustinho.desktop` (`Icon=rustinho`) | AppImage: `linuxdeploy --icon-file …` (todas as medidas) no `.github/workflows/montar.yml`; o `.desktop` aponta para o nome `rustinho` |
| **Linux** — arquivos soltos | `instalador/rustinho-256.png`, `instalador/rustinho.png` (512) | referência do instalador / uso manual |
| **Windows** — executável, atalhos, instalador | `instalador/rustinho.ico` (16, 20, 24, 32, 40, 48, 64, 128, 256; cada quadro é um PNG) | `app/build.rs` (`set_icon`, no executável); `instalador/rustinho.iss` (`SetupIconFile`, atalhos do menu e da área de trabalho) |
| **Android** — ícone do aplicativo (APKs de 32 e 64 bits usam os mesmos recursos) | `android/pacote/res/mipmap-{mdpi 48, hdpi 72, xhdpi 96, xxhdpi 144, xxxhdpi 192}/ic_launcher.png` | `android/pacote/AndroidManifest.xml` (`android:icon="@mipmap/ic_launcher"`) |

## O que **não** foi mudado e está pendente de decisão

Veja `PENDENCIAS.md`: **PEND-11** (autorização para usar o símbolo da Rust — registrada à parte, não resolvida) e **PEND-12** (cantos pretos, ícone adaptativo do Android e versão simplificada em 16 px: propostas que mudariam a aparência e dependem da sua aprovação).
