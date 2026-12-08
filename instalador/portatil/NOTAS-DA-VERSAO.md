## Rustinho 0.9.19 Beta

Esta é uma versão de teste. **Ela é para lojas novas:** comece uma loja nova nela. Os dados de uma loja feita numa
versão anterior não abrem nesta Beta. O Rustinho os guarda intactos, numa pasta à parte, e oferece "Começar uma loja
nova". Quem testou a versão 0.9.19-dev.2 continua com os dados dela.

### Como instalar

- Linux: baixe o arquivo `.AppImage`, dê permissão de execução e abra. Se ele não abrir, instale o pacote `libfuse2`
  (ou `fuse2`) da sua distribuição.
- Windows: baixe o `.zip`, extraia numa pasta e abra o `rustinho.exe`. Como o programa não tem assinatura paga, o
  Windows pode mostrar "O Windows protegeu o computador": clique em "Mais informações" e em "Executar assim mesmo".
  Se o Windows perguntar sobre o Firewall, permita (portas 47820 e 47821).
- O Windows desta Beta é a versão **portátil**: ela troca dados só com outro Rustinho portátil, não com o do Linux.
  Numa loja com vários computadores, use o mesmo sistema em todos.
- Use **a mesma versão em todos os computadores** da loja.

### O que mudou desde a 0.9.18

- A loja não depende mais de um computador principal. Cada gerente tem a própria conta, protegida por senha (no mínimo
  4 caracteres). Quem cria a loja recebe um código de recuperação pessoal, que serve para restaurar a cópia de
  segurança: guarde-o bem.
- Um computador novo entra na loja pelo convite, e um gerente aprova. Não existe mais "senha da rede".
- Um gerente cria outros gerentes. Cada conta de gerente tem 20 mudanças para toda a vida dela: trocar a própria senha
  ou criar um gerente gasta uma. As telas mostram quantas ainda restam. Quando acabam, a conta continua entrando
  normalmente, mas não troca mais a senha nem cria gerentes nesta Beta.
- Abertura e cópias de segurança mais claras: quando algo não dá certo, a tela diz o que fazer, com "Tentar de novo".
- Fiscal: a configuração numa sequência só, a descoberta dos dados fiscais nas notas que a loja já emitiu e as regras
  de substituição tributária com fonte. *(A emissão de nota fica para depois: "em breve".)*
- Estoque e compras: juntar peças iguais, código do fornecedor em disputa resolvido na tela, leitura tolerante do XML
  da nota.
- Vendas e dinheiro: o orçamento vencido vira venda pelos preços dele, a compensação do pagamento a mais com um clique
  do gerente, e só o gerente desfaz a devolução de um cheque.
- A navegação guiada e as janelinhas foram revistas, e nada fica cortado.

### O que ainda não existe nesta Beta

- Um gerente deixar de ser gerente e continuar na loja como caixa.
- Um gerente sair da loja pela própria conta, e indicar quem fica no lugar dele.
- Uma conta nova ocupar o lugar de uma conta antiga.
- Trocar o código de recuperação por um novo.
- Trocar uma senha esquecida. Nesta Beta, o código de recuperação serve para restaurar a cópia de segurança; trocar a
  senha pelo código ainda não existe. Os outros gerentes ainda não têm código. Por isso, **todo gerente, inclusive quem
  criou a loja**, precisa guardar bem a própria senha: se esquecer, ninguém consegue trocá-la nesta Beta.
- Mais mudanças para uma conta de gerente que já usou as 20.
- Emitir nota fiscal: em breve.
- Cópia de segurança no Google Drive: fica para a 0.9.20. As cópias no computador e no pen drive continuam.
- Lojas parceiras e troca por Bluetooth: na 0.9.20.
- Celular (Android): fora desta versão.

### Conferir os arquivos

A "conferência" (SHA-256) de cada arquivo está na página da versão e no arquivo `SHA256SUMS.txt` publicado junto. Ela
só bate se o arquivo baixado é exatamente o publicado. Não é obrigatório conferir.

### Como avisar um problema

Fale com quem instalou o Rustinho para você, ou abra um aviso na aba "Issues" da página do Rustinho no GitHub. Diga o
que estava fazendo e o que apareceu na tela.
