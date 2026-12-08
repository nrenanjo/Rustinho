<p align="center"><img src="instalador/rustinho-256.png" width="128" alt="Rustinho"></p>

# Rustinho

Sistema para loja de autopeças: balcão de vendas, estoque, compras pelo XML da NF-e, caixa, crediário, financeiro, trocas e devoluções, ordem de serviço (oficina), etiquetas com código de barras, painel e backup (neste computador e no pen drive; o Google Drive volta na versão 0.9.20). Vários caixas trabalham juntos pelo Wi-Fi e continuam vendendo sem internet.

Feito em **Rust** (regras e banco de dados) com **Qt 6 / QML** (telas). Código livre, licença **MIT**.

## Baixar

Na página [**Releases**](https://github.com/nrenanjo/Rustinho/releases), na versão mais nova:

| Sistema | Arquivo |
|---|---|
| Windows 10 e 11 (64 bits) | `Rustinho-…-Windows-instalador.exe` |
| Linux (64 bits) | `Rustinho-…-Linux-x86_64.AppImage` |
| Android 9 ou mais novo (64 bits) | `Rustinho-…-Android.apk` |
| Android 9 ou mais novo (32 bits, celulares de entrada) | `Rustinho-…-Android-32bits.apk` |

**Windows:** abra o instalador e vá em Avançar até Concluir. Como o instalador não tem assinatura paga, o Windows pode mostrar "O Windows protegeu o computador": clique em **Mais informações → Executar assim mesmo**.

**Linux:** dê permissão de execução e abra:

    chmod +x Rustinho-*.AppImage
    ./Rustinho-*.AppImage

**Android:** baixe o `.apk` no celular (se aparecer "O app não foi instalado", use o de 32 bits) e toque nele. Na primeira vez o Android pede para **permitir instalar apps desta fonte** (do navegador ou do gerenciador de arquivos): permita e toque em Instalar. Para atualizar, instale o `.apk` novo por cima: os dados ficam.

## Primeira vez

1. Nome da loja, nome deste computador (ex.: Caixa 1) e o seu usuário com senha.
2. Em **Configurações → Loja**, preencha o CNPJ e o estado.
3. Em **Configurações → Backup**, confira a pasta das cópias (dá para usar um pen drive). O Google Drive volta na versão 0.9.20. As cópias saem sempre trancadas; para restaurar, o Rustinho pede a senha de um gerente (use uma senha forte, de 8 ou mais letras e números).
4. Outros caixas: na primeira vez, escolha **"Já uso o Rustinho em outro caixa da loja"**. Ele mostra um código; num caixa da loja, o gerente abre **Configurações → Caixas da loja → Aprovar caixa novo**, digita o código e gera o convite, que o caixa novo usa para entrar.

O [**Manual**](MANUAL.md) explica cada parte.

## Compilar

Precisa de Rust (stable) e Qt 6 (qtbase e qtdeclarative).

    ./compilar.sh      # Linux: mostra o que falta instalar, compila e deixa ./rustinho
    cargo test -p rustinho-base -p rustinho-nucleo

A cada envio para a `main`, o GitHub monta o instalador do Windows, o AppImage (`.github/workflows/montar.yml`) e o APK do Android (`.github/workflows/android.yml`, Qt for Android + CMake). Quando a versão do `Cargo.toml` é nova, os três vão para Releases.

O APK publicado é assinado com a chave da loja, guardada nos segredos do GitHub (veja `android/assinatura/LEIA.md`). Sem ela, a montagem faz só um APK de teste, que não vai para Releases.

## Organização

- `nucleo/`: regras da loja e banco de dados (SQLite), sem interface. Tudo testável com `cargo test`.
- `app/`: as telas (`qml/`), a ponte com o núcleo (`src/`), impressão em PDF (`cpp/`) e as fontes (`fontes/`, licença OFL).
- `instalador/`: instalador do Windows (Inno Setup), ícone e atalho do Linux.
- `android/`: o app de Android (as mesmas telas e o mesmo núcleo), `app/qml_android/` tem o leitor pela câmera.

## Licença

[MIT](LICENSE). As fontes (Cormorant Garamond, Source Sans 3 e Source Serif 4) têm licença OFL, em `app/fontes/LICENCAS/`. O rclone, que vai junto nos instaladores, é MIT.
