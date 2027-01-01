Versão de desenvolvimento, para testes.

# Rustinho 0.9.20-dev.4.2

A Dev4 e a Dev4.1 ficaram só como marcas, sem publicação, e foram substituídas pela Dev4.2. O teste de virada do ano agora confere horários fixos em Brasília e em UTC. As regras fiscais continuam iguais.

Para Windows, baixe `Rustinho-0.9.20-dev.4.2-Windows-portatil.zip`. Para Linux, baixe `Rustinho-0.9.20-dev.4.2-Linux-x86_64.AppImage`.

**Use só com dados de teste.** Se dois caixas sem comunicação cancelarem a mesma venda, as peças podem voltar ao estoque mais de uma vez e a gaveta da venda pode mostrar dinheiro que já foi devolvido. Estornar o mesmo recebimento nos dois também pode duplicar a movimentação de dinheiro. Faça cada operação em um único caixa e confira os saldos quando a comunicação voltar. Pode ser preciso corrigir o estoque ou o saldo à mão.

## Correções da Dev4.2

- Os avisos dispensados usam a mesma referência de tempo ao gravar e ao conferir os 45 minutos.
- A tela virtual do teste de gerentes continua ativa entre as janelas de cadastro.
- A busca envia a gravação de cada edição para uma fila. A lista pode responder enquanto o disco termina a gravação.

## Antes de abrir

1. Deixe os caixas terminarem de trocar dados e feche o Rustinho em todos eles. Guarde uma cópia da pasta de dados de cada caixa em outro local.
2. Atualize todos os caixas juntos. A dev.3 e a dev.4.2 não trocam dados entre si. Na dev.3, isso pode parecer um problema de rede.
3. Para continuar uma loja de teste da dev.3, siga as instruções do seu computador abaixo. O Rustinho confere os dados e faz uma cópia antes de atualizá-los. **Guarde a pasta original.** A dev.3 pode recusar a loja atualizada com o aviso de que ela “parece de outra linha de versões”. Não tente voltar à dev.3 com os dados da dev.4.2.

**Windows portátil.** Extraia o ZIP em uma pasta nova. Para começar do zero, basta abrir o Rustinho nessa pasta. Para continuar o teste da dev.3, antes de abrir, copie a pasta `dados` inteira da dev.3 para a pasta nova, no mesmo computador. Se já existir uma pasta `dados` no destino, escolha outra pasta para extrair o ZIP. O portátil usa as portas 47820 e 47821. Ele troca dados só com outro Rustinho portátil.

**Linux.** Para começar uma loja separada, use uma pasta nova. Se `rustinho-dev4` já existir, escolha outro nome no comando. Na pasta do AppImage, execute

```sh
env RUSTINHO_DADOS="$HOME/rustinho-dev4" ./Rustinho-0.9.20-dev.4.2-Linux-x86_64.AppImage
```

Para continuar o teste da dev.3, use no comando **o mesmo caminho da pasta de dados que esse caixa usava na dev.3**. Se mudar o caminho, o Rustinho pode reconhecer o computador como um caixa novo e pedir outra aprovação.

## Avisos e janelinhas no abismo

O abismo é o espaço preto que se abre na tela. Agora ele reúne os avisos, inclusive “Não salvo” e “Guardado às”, a guia e as janelinhas do Rustinho.

- **Aviso temporário.** Some sozinho em 5 segundos no Início e em 10 segundos nas outras telas. Um clique em qualquer parte do abismo fecha os temporários à vista. Não há seta para esses avisos.
- **Aviso que volta, erro ou aviso com botão.** Clique na própria pílula para dispensar só aquele aviso. Se você dispensar um lembrete do Início sem resolver a pendência, ele volta em 45 minutos. Para executar uma ação, use o botão do aviso.
- **Vários avisos.** Até três ficam à vista. Para ver os demais, role com a roda do mouse ou arraste. Os detalhes e as opções abrem no mesmo espaço.
- **Janelinhas.** Ao escolher uma opção, receber uma venda ou pedir a senha do gerente, o abismo se abre abaixo da linha tocada ou do cabeçalho. O restante da tela fica à vista e espera sua resposta. Se faltar espaço, role dentro do abismo. Em uma janela muito baixa, a janelinha pode abrir no centro da tela.
- **Nada se perde.** O que você preenche nas janelinhas de dinheiro, encomenda, conta, cheque e ordem de serviço também fica guardado. Se precisar sair, escolha **Anotar** e continue depois em **Rascunhos**.
- **Dely e Cerejeira, de dia e de noite.** As janelinhas ficam direto no preto, sem cartão em volta. O texto solto é branco. Os campos, botões e opções mantêm as cores do tema.
- **Guia.** A frase fica no abismo e a luz indica o campo. Se faltar só um dado de outra tela, a guia pode pedir esse dado ali mesmo ou oferecer a opção de abrir a tela.
- **Seta de voltar.** Só aparece para o que fica aberto, como a guia, o modo seguro e as janelinhas. Se uma janelinha abrir outra, a seta volta à anterior com o que você digitou. Na guia, permite desistir. No modo seguro, você pode voltar à tela anterior, mas o aviso permanece até resolver o problema.

## Busca no Início e privacidade

- **Ir para.** Digite o nome de uma função ou configuração, como Backup, Etiquetas ou Sangria. O atalho leva à tela e mantém as permissões da loja. Você decide se vai executar a ação.

- **Pílulas móveis.** Arraste as listas do Início e os filtros de Peças ou use **Alt + seta**. Com dois filtros de peças ligados, escolha **Combinar** ou **Em blocos**. No Início, **No mínimo** e **Sem estoque** também funcionam sem digitar.

- **Busca no Início.** Digite dois caracteres ou mais e escolha as listas pelas pílulas. Cada bloco mostra o total e até cinco resultados. **Ver todos** abre a lista com a busca preenchida. **Rascunhos** também ganhou uma barra de busca própria.
- **Atalhos no Início.** **F11** leva o cursor à barra. **Esc** fecha primeiro a sugestão ou o pedido de senha aberto. Com a barra livre, **Esc** limpa a busca e mostra as funções. **Enter** abre a ficha de um código exato de peça quando ele é único, mesmo com **Peças** desligada.
- **Busca por campos.** Combine palavras em qualquer ordem. Em Oficina, procure pelo telefone, pelo mecânico ou pela previsão. Em Compras, procure pela data de emissão. O Início usa as mesmas datas das duas listas.
- **Corretor.** As barras de busca seguem **Configurações › Corretor**. A sugestão só substitui o texto quando você aceita. O Corretor ignora códigos e senhas.
- **Olho de Hórus.** O botão e **F12** revelam os dados comuns. Para ver dados protegidos, até o gerente precisa confirmar a senha no abismo. Após 15 segundos sem usar o teclado ou o mouse, esses dados voltam a ficar cobertos. A regra vale também nos blocos **A pagar** e **Cheques** do Início.

## Telas reorganizadas

As telas do computador ganharam a mesma organização, no Dely e no Cerejeira, de dia e de noite. Os recursos continuam no Rustinho, alguns em outro lugar da tela.

- **Listas.** Clique em qualquer parte da linha para abrir. A trave à esquerda mostra a linha atual, acompanha o mouse e as setas do teclado, e o **Enter** abre.
- **Peças.** Abaixo da busca ficam os filtros **Mostrar inativas**, **Preço à mão**, **No mínimo** e **Sem estoque**, com a contagem do cadastro inteiro. Ligue **No mínimo** e **Sem estoque** juntos para montar a lista de compras. **Limpar filtros** aparece quando há filtro ligado.
- **Ordem das peças.** Escolha **Modificado/incluso por último**, **A-Z** ou os dois. Com os dois, a lista se divide em blocos, por dia, por entrada ou das duas formas, e cada bloco fica em ordem alfabética.
- **Código do fornecedor.** Na ficha da peça, o cartão **Peça** mostra o código que veio no XML. No cadastro à mão, escreva o fornecedor e o código, e toque em **+** para acrescentar outro fornecedor. Quando chegar o primeiro XML de um fornecedor escrito à mão, o Rustinho pergunta se é o mesmo antes de juntar os dois.
- **Vender com o caixa fechado.** O botão principal vira **Abrir caixa** e leva até lá. A venda fica guardada.
- **Assistente de XML.** Há um atalho fixo no Início. Em Peças, o aviso de pendências só aparece quando há alguma.
- **Tecla Esc.** Fora da busca do Início, faz o mesmo que a seta de voltar à vista quando não há sugestão do Corretor para fechar.

## Laya

O Laya ajuda a achar peças em português. Funciona sem internet e aprende com as escolhas feitas neste computador. As sugestões por si só não mudam o estoque, o preço nem o cadastro.

O **L** no canto inferior direito da linha identifica cada sugestão do Laya em Peças, em Vender e no assistente de XML.

- **Busca de peças.** A lista habitual aparece primeiro. O Laya pode mudar a ordem e acrescentar peças parecidas no fim, sem retirar os resultados da busca. A busca por código continua como antes.
- **Assistente de XML.** Quando aparecer “Parece a peça…”, confira a descrição e o código. Toque em **É esta** apenas se for a peça certa.
- **Configurações › Laya.** Você pode ligar ou desligar a ajuda nas buscas e no assistente separadamente. **Seguir o computador** vem ligado. Se a leitura das descrições demorar, o Rustinho pode comparar só as palavras. Desligue essa opção para que o Laya leia as descrições mesmo quando demorar.
- Em 96 buscas de teste, comparar as descrições em uma só ordem manteve o número de acertos da comparação nas duas ordens, com metade dos cálculos. Esse teste não mede o ganho sobre a dev.3.

## Outras novidades e mudanças

- **Configurações.** Qualquer pessoa que entrou no Rustinho pode abrir **Impressão**, **Aparência**, **Corretor**, **Laya** e **Sobre**. Atenção ao recado no pé da folha em Impressão. A mudança vale para a loja toda. As outras abas continuam protegidas. Para consultar **Caixas**, **Histórico** ou **Backup**, basta uma autorização de gerente na entrada. Para fazer alterações, o Rustinho pode pedir a senha de novo.
- **Esqueci minha senha.** Na entrada, o gerente pode criar outra senha com o nome do cadastro e o código de recuperação. Para trocar o código, use **Configurações › Loja › Minha senha › Gerar código novo**. Guarde o código em local seguro. A senha ou o código anterior ainda pode abrir cópias antigas.
- **Assistente de XML.** Você pode abrir os lotes com o mouse. **Peças novas** mostra o custo por unidade da nota. Para conferir cadastros repetidos, abra **Duplicatas**.
- **Senha do gerente em Duplicatas.** Juntar duas peças pede a senha, porque soma o estoque e não se desfaz. Nas diferenças entre caixas, ela é pedida quando a escolha envolve dinheiro, preço ou outro dado que o caixa não pode mudar sozinho.
- **Compras.** Se a soma das parcelas for diferente do total da compra, confira a nota. Para manter a diferença, é preciso autorização do gerente.
- **Desconto na venda.** Em **Configurações › Vendas**, defina um máximo para peças e outro para serviços. Uma ficha com preço independente usa o limite dela. Acima do limite, é preciso autorização do gerente. Se o limite aplicável estiver em branco ou for zero, qualquer desconto exige autorização.
- **Receber e A pagar.** Você também pode informar o desconto em porcentagem.
- **Devolução.** O valor abate primeiro o que o cliente ainda deve no crediário daquela venda.
- **Comissões.** Feche primeiro o período mais antigo em aberto. Se você cancelar uma venda ou desfizer uma devolução depois do fechamento, o acerto entra no período aberto. O fechamento anterior fica como estava.
- **Cheques.** Em **Financeiro › Cheques**, escolha **Pagar conta** para usar um cheque recebido no pagamento de contas de um mesmo fornecedor. O Rustinho paga primeiro as que vencem antes. A sobra vira crédito com esse fornecedor.
- **Etiquetas.** Se a peça estiver em oferta, escolha qual preço imprimir, o normal ou o da oferta. As barras do código automático ficaram mais largas, para o leitor achar com mais facilidade. Se ainda saírem finas demais na folha escolhida, o Rustinho avisa antes de imprimir.
- **Vários caixas.** Ao voltar a trocar dados, o Rustinho avisa sobre contagens da mesma peça, depósitos do mesmo cheque, estornos do mesmo pagamento e fechamentos de comissão com períodos em comum. Confira os lançamentos antes de corrigir.

## Defeitos conhecidos e cuidados

**Quando os caixas ficam sem comunicação**, deixe uma só pessoa cuidar de cada operação em um único caixa. Espere a troca de dados terminar antes de fechar comissões ou desfazer lançamentos. Mesmo com um aviso, o estoque ou o dinheiro pode precisar de correção.

- Se dois caixas cancelarem a mesma venda, desfizerem a mesma devolução ou estornarem a mesma compra, confira o estoque e acerte as quantidades.
- Estornar o mesmo recebimento ou pagamento nos dois caixas pode duplicar a movimentação de dinheiro. No caso de um pagamento, confira em qual conta ou gaveta o dinheiro voltou e resolva o aviso.
- O estoque e as contas podem divergir se um caixa descartar uma nota e o outro a lançar. Se os dois lançarem a mesma nota, confira as entradas antes de estornar. Só toque em **Entendi** depois de acertar o estoque. Essa confirmação muda quanto o estorno retira.
- Evite desfazer o cadastro de um lote do assistente ou da importação enquanto outro caixa lança uma compra com essas peças.
- Antes de cancelar uma parcela, conta, compra ou vale, confira se outro caixa já recebeu, pagou ou usou o valor.
- Se dois caixas fecharem a mesma comissão, confira os pagamentos e desfaça o fechamento incorreto. Se fechar antes de chegarem todas as vendas e devoluções, pode faltar valor no cálculo.
- Se um caixa mudar o lucro sugerido enquanto outro cadastra uma peça, confira o preço da peça nova. Ela pode ter ficado com o preço calculado antes da mudança.
- Um orçamento pode aparecer incompleto enquanto chega de outro caixa. Aguarde e confira os itens antes de usá-lo.

**Outros cuidados**

- Em **Local na prateleira**, confira a sugestão do corretor antes de usar **Tab**.
- Se um cheque devolvido pelo banco foi encerrado com acerto, por um valor menor, a venda ainda não aceita devolução de peças. O aviso mostra o motivo e o valor recebido.
- Ao desfazer a devolução de um cheque da dev.3, o Rustinho pode pedir que você confira a dívida em **Receber**. Se não conseguir identificar a dívida com segurança, ele mantém o cheque e o saldo como estão.
- Uma devolução em vale feita na dev.3 pode impedir o estorno de um recebimento da mesma venda.
- **Gerente que voltou ao cargo na dev.3.** Se a pessoa deixou de ser gerente e voltou ao cargo ainda na dev.3, e o relógio do computador em que ela saiu estava mais de 2 minutos adiantado, ela pode voltar a ser caixa ao atualizar. O Rustinho avisa na entrada. Para entrar, use a senha de caixa escolhida ao deixar a gerência. Outro gerente pode devolver o cargo em **Usuários**.
- O abismo pode travar por um instante ao abrir, fechar ou rolar a tela com ele aberto. No teste com placa de vídeo, 6 das 60 medições ficaram fora do limite de quadros perdidos.
- Em um cadastro de 20 mil peças, houve pausas durante a digitação na busca. Confira o texto e o resultado antes de abrir a ficha.

## O que foi conferido

Com o olho fechado, conferimos os valores na ficha de A pagar e nas janelas de depósito, repasse, devolução de cheque e fechamento de comissão. Também testamos a abertura e o fechamento de telas. Essas verificações usaram dados de teste.

## Ainda em andamento

Novos percursos da guia, como “Preparar a loja”, Bluetooth e a devolução de venda com acerto de cheque. O backup no Google Drive e a consulta automática à SEFAZ continuam desligados. A tela Fiscal e a emissão de notas ficam para a 0.9.22.

## Pacotes de teste

Windows portátil (ZIP) e Linux (AppImage de 64 bits). O arquivo `SHA256SUMS.txt` permite conferir se os pacotes baixados estão completos e iguais aos publicados.
