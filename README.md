<p align="center"><img src="instalador/rustinho-256.png" width="128" alt="Rustinho"></p>

# Rustinho

Sistema para loja de autopeças: balcão de vendas, estoque, compras pelo XML da NF-e, caixa, crediário, financeiro, trocas e devoluções, ordem de serviço (oficina), etiquetas com código de barras, painel e backup (neste computador e no pen drive; o Google Drive volta na versão 0.9.20). Vários caixas trabalham juntos pelo Wi-Fi e continuam vendendo sem internet.

Feito em **Rust** (regras e banco de dados) com **Qt 6 / QML** (telas). Código livre, licença **MIT**.

## Baixar

Na página [**Releases**](https://github.com/nrenanjo/Rustinho/releases), na versão mais nova:

| Sistema | Arquivo |
|---|---|
| Linux (64 bits) | `Rustinho-…-Linux-x86_64.AppImage` |
| Windows 10 e 11 (64 bits) | `Rustinho-…-Windows-portatil.zip` |

**Linux:** dê permissão de execução e abra:

    chmod +x Rustinho-*.AppImage
    ./Rustinho-*.AppImage

**Windows:** extraia o `.zip` numa pasta e abra o `rustinho.exe`. Como o programa não tem assinatura paga, o Windows pode mostrar "O Windows protegeu o computador": clique em **Mais informações → Executar assim mesmo**.

Use a mesma versão em todos os computadores da loja. O Windows desta versão é o **portátil**: ele troca dados só com outro Rustinho portátil (portas 47820 e 47821), não com o do Linux. O celular (Android) está fora desta versão.

## Primeira vez

1. Nome da loja, nome deste computador (ex.: Caixa 1) e o seu usuário com senha.
2. Em **Configurações → Loja**, preencha o CNPJ e o estado.
3. Em **Configurações → Simultaneidade → Backup**, confira a pasta das cópias (dá para usar um pen drive). O Google Drive volta na versão 0.9.20. As cópias saem sempre trancadas; para restaurar, o Rustinho pede a senha de um gerente ou o código de recuperação de quem criou a loja (use uma senha forte, de 8 ou mais letras e números, e guarde bem a senha e o código).
4. Outros caixas: na primeira vez, escolha **"Já uso o Rustinho em outro caixa da loja"**. Ele mostra um código; num caixa da loja com a **troca de dados ligada**, o gerente abre **Configurações → Simultaneidade → Caixas → Aprovar caixa novo**, digita o código e gera o convite, que o caixa novo usa para entrar.

O [**Manual**](MANUAL.md) explica cada parte.

## Compilar

Precisa de Rust (stable) e Qt 6 (qtbase e qtdeclarative).

    ./compilar.sh      # Linux: mostra o que falta instalar, compila e deixa ./rustinho
    cargo test -p rustinho-base -p rustinho-nucleo

A cada envio, o GitHub testa e monta o AppImage e o ZIP portátil do Windows (`.github/workflows/validar.yml`).

## Organização

- `nucleo/`: regras da loja e banco de dados (SQLite), sem interface. Tudo testável com `cargo test`.
- `app/`: as telas (`qml/`), a ponte com o núcleo (`src/`), impressão em PDF (`cpp/`) e as fontes (`fontes/`, licença OFL).
- `instalador/`: instalador do Windows (Inno Setup), ícone e atalho do Linux.
- `android/`: o app de Android (fora desta versão), `app/qml_android/` tem o leitor pela câmera.

## Licença

[MIT](LICENSE). As fontes (Cormorant Garamond, Source Sans 3, Source Serif 4 e, no cartão do código de recuperação, Edu NSW ACT Cursive e JetBrains Mono) têm licença OFL, em `app/fontes/LICENCAS/`. O rclone, que vai junto nos instaladores, é MIT.
