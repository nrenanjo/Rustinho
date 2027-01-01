# Manual do Rustinho

Este manual reúne as mudanças de cada versão. As instruções atualizadas valem para a **0.9.20-dev.4.2**, uma versão de teste para computador. Use apenas dados de teste. Para baixar e instalar, veja o [README](README.md).

## O que já funciona

- **Primeira vez:** nome da loja, nome deste computador (ex.: Caixa 1) e o seu usuário.
- **Entrada:** cada pessoa clica no próprio nome e digita a senha. Depois de 5 senhas erradas, espera 30 segundos.
- **Senhas:** só se exige o tamanho (no máximo 128 numa senha nova): pelo menos **4 caracteres** para operador e para gerente. Para gerente, recomendamos uma senha maior, como uma frase curta: ela também protege a loja e as cópias de segurança (quanto mais longa, melhor). Vale qualquer letra, número, espaço ou símbolo. Quem já tinha senha curta continua entrando sem bloqueio, com aviso até trocar.
- **Início:** todas as funções, sempre na mesma ordem. A **estrelinha** de cada uma põe a função no começo da tela (até 4); clicar de novo a devolve. No toque, segurar o dedo na função faz o mesmo. As setas do teclado andam pelas funções. As que ainda não ficaram prontas aparecem como "em breve".
- **Peças:** uma busca só, que acha a peça por código interno, código de barras, código original, equivalente, nome, marca, carro e ano (ex.: `pastilha gol 2015`, `vw gol 1.6`, `32206a`).
- **Cadastro de peça:** uma tela só, sem abas:
  - dados da peça;
  - preços: custo, % sobre o custo e revenda, que se calculam nos dois sentidos, mais 4 tabelas em "Outros preços";
  - **Acompanhar tabela principal:** a peça nova já vem com esta marca. Com ela, os preços seguem o lucro sugerido das tabelas. Digitar um preço ou um lucro, mesmo que seja o valor que já estava lá, desliga a marca, e as tabelas não mexem mais nos preços daquela peça. Escrever de novo o lucro que já estava lá não muda o preço. Mudou de ideia antes de salvar? É só marcar de novo. Depois de salvar, marcar de novo mostra antes os preços que mudam e pede a senha de um gerente;
  - **Quando o custo muda:** a peça guarda o % de lucro, e o preço é refeito com ele. Isso acontece ao mudar o custo na ficha e na compra que atualiza os preços, também nas peças sem a marca. Só o preço que você acabou de digitar, e ainda não salvou, fica como está;
  - se os preços da peça mudarem com a ficha aberta (outro caixa, uma compra), o Rustinho avisa ao salvar, mostra o que mudou e guarda tudo o que você digitou. Vale também para um rascunho retomado;
  - estoque inicial, mínimo e local;
  - aplicações (carros e anos) e equivalências (outras marcas);
  - fiscal básico (NCM, CEST, origem, ANP);
  - histórico de quem mudou o quê.
- **Ajuste de estoque:** com a quantidade contada e o motivo, que fica registrado.
- **Usuários** permite cadastrar pessoas, mudar o acesso e trocar senhas. Quem vê só **Sair** precisa de um gerente para alterar cadastros. Salve as mudanças antes de escolher outra pessoa ou sair da tela.
- **Configurações** reúne os dados da loja, os ajustes deste computador e as permissões. Para mudar a própria senha de gerente, abra **Loja › Minha senha**.
  - **Lucro sugerido:** cada tabela tem um para peças e outro para serviços. Ele vale para o que é novo e para o que já está cadastrado. Quem teve o preço mudado à mão fica como está.
  - **Confira os preços:** antes de mudar, o Rustinho mostra quantos preços mudam, quais são, quantos ficam como estão e por quê. Só muda depois que você confirma e um gerente digita a senha. Se algum preço mudar nesse meio-tempo, nada é gravado: a conferência é refeita, e o que você digitou continua na tela.
  - **Reaplicar uma tabela:** devolve ao lucro da tabela as peças que a acompanham e ficaram com outro lucro. Tem a mesma conferência e a mesma senha.

### Novo na etapa 2

- **Clientes e fornecedores:** um cadastro só (uma empresa pode ser as duas coisas). CPF e CNPJ conferidos, inclusive o CNPJ novo com letras. Busca por nome, CPF/CNPJ, telefone, cidade ou **placa do carro**. Carros do cliente, limite de crédito e histórico de alterações.
- **Compras pelo XML da NF-e:**
  1. Em Compras, **Importar XML** (F2) ou arraste os arquivos para a janela. Dá para escolher vários de uma vez.
  2. O Rustinho confere a assinatura digital da nota. Uma nota sem assinatura válida, de teste ou com certificado fora da ICP-Brasil não entra como compra. Confira o motivo em **Ver os motivos**.
  3. Se o fornecedor ainda não estiver cadastrado, o Rustinho cria a ficha. Se houver mais de uma ficha para o mesmo documento, confira qual usar.
  4. Cada item tenta se ligar sozinho a uma peça: pelo código que o fornecedor usou da última vez, pelo código de barras ou pelo código original/equivalente. O que não for achado fica em rosa: **Escolher peça**, **Cadastrar nova** ou **Não lançar**. A peça nova nasce com o custo da nota e o preço do lucro sugerido das tabelas, e continua acompanhando as tabelas. Sem lucro sugerido, ou num brinde sem custo, ela fica sem preço de revenda: a compra avisa, e o preço é digitado na hora da venda.
  5. Caixa com várias peças: diga quantas peças vêm em cada unidade da nota.
  6. **Frete pago à parte** (transportadora) é dividido entre as peças pelo valor de cada uma.
  7. O custo de cada peça já inclui frete, seguro, IPI e ICMS-ST, menos o desconto (o Simples Nacional não aproveita esses créditos).
  8. **Autorização da SEFAZ.** A consulta automática está desligada. O gerente confere a chave no portal da NF-e e toca em **Registrar conferência…** na compra. Escolha o resultado da consulta e informe a data e a hora. Para nota autorizada, confira se o protocolo é o mesmo do XML. Confirme com a senha do gerente. O Rustinho guarda a conferência no histórico e bloqueia o lançamento de nota rejeitada, cancelada ou denegada.
  9. **Lançar no estoque** (F2). Depois de conferir a autorização da nota, revise os itens e os custos. As peças marcadas para entrar vão para o estoque. Confira os preços antes de confirmar.
  10. Confira as parcelas antes de lançar. Se a soma for diferente do total da compra, um gerente precisa autorizar. Veja se outro caixa já lançou a nota, principalmente se a rede caiu. Para desfazer um lançamento, abra a compra e toque em **Estornar**. O custo e os preços não voltam aos valores anteriores.
  11. **Venda para entrega futura.** O fornecedor pode mandar uma nota de cobrança (CFOP 5922 ou 6922) e outra de entrega (5116, 5117, 6116 ou 6117). Confira o que já entrou para não repetir estoque nem contas. Marque **Não lançar** nos itens que já entraram. Se nenhum item for entrar, o botão de confirmação diz **Lançar sem peças**.
      - Na remessa, confira os códigos e as quantidades das notas anteriores. Se a cobrança só gerou parcelas, lance as peças na remessa. Em caso de dúvida, confira as duas notas e o estoque antes de lançar.
      - Se as duas notas trazem as mesmas parcelas, o aviso pede para desmarcar **Lançar as parcelas no A pagar** na segunda.
      - O **frete pago à parte** faz parte do custo das peças. Informe o frete na nota que dá entrada nas peças. Se já tiver lançado essa nota sem o frete, confira os custos antes de fazer qualquer estorno.
      - Se estornar a nota que deu entrada nas peças, confira se o Rustinho indica uma remessa que ficou sem dar entrada por causa dela. Confira as duas notas, as contas e o estoque antes de lançar de novo.
- **Conferência fiscal** em **Configurações › Fiscal**
  - Regras de substituição tributária por estado, começo do CEST e período, que o contador pode mudar.
  - Já vem com a regra de São Paulo: autopeças (CEST 01) e pneus (CEST 16) saíram da ST em **01/10/2026** (Portaria SRE 34/2026). Desde então, venda dentro do estado = **CSOSN 102 / CFOP 5102** (antes, 500 / 5405).
  - Lista as peças com CSOSN fixado que não combina com a regra (como as que vêm de outro sistema) e passa todas para **automático** com um clique.
  - Lista peças sem NCM e peças com NCM de autopeça sem CEST.
- **Na ficha da peça:** CSOSN (automático ou escolhido), o CFOP que a venda vai usar, aviso em rosa quando não combina com a regra, marcação de **PIS/Cofins monofásico** e os códigos que cada fornecedor usa para a peça.

**Importante:** o Rustinho sugere e avisa, mas quem decide a tributação é o contador. Confira com ele antes de usar em notas de verdade.

### Novo na etapa 3

- **Vender** (balcão):
  - Uma busca só: passe o **leitor de código de barras** ou digite código, nome, código original ou carro. Cada resultado mostra **estoque, local e preço**.
  - `3*` antes do código ou do nome põe 3 unidades (ex.: `3*7891234567895`, `2*vela`). Passar o mesmo código de novo soma 1.
  - No carrinho dá para mudar a quantidade, o preço e o desconto (em R$ ou %). Acima do desconto permitido, peça autorização a um gerente.
  - Se a quantidade passar do estoque, confira o que pode entregar agora. Para a parte que falta, use **Encomendar?**.
  - Cliente opcional: busque por nome, CPF, telefone ou **placa**, ou só digite um nome.
  - **Receber** (F2) permite combinar formas de pagamento. Toque na forma desejada para preencher o que falta. Confira o troco antes de concluir a venda.
  - Depois de receber: **Imprimir comprovante** (A4). O comprovante não é documento fiscal e diz isso.
- **Orçamentos:** em **Vender**, **Salvar como orçamento** (F6), com validade e observações. Em **Orçamentos**, abra o orçamento e toque em **Imprimir** ou em **Vender** para levar os itens ao carrinho. Orçamento vencido também vira venda **pelos preços do orçamento** (0.9.19), **só para o cliente do orçamento e até a quantidade orçada**; a mais vai em outra linha, pelo preço de hoje. Abaixo do preço do orçamento, vale o desconto máximo de sempre.
- **Caixa.** Abra com o troco da gaveta. Acompanhe as vendas, as sangrias e os suprimentos. Para conferir o saldo com o olho fechado, use **F12**. No fechamento, informe o dinheiro contado e confira se sobrou ou faltou. Abra a venda para reimprimir o comprovante ou pedir o cancelamento. Se já houve devolução, confira a devolução antes de cancelar.
- **Preços na compra.** Para recalcular preços, marque **Atualizar o preço de revenda pelo % de lucro de cada peça**. Se o custo cair, confira se deseja baixar também o preço de venda. Com a opção desmarcada, os preços das peças já cadastradas ficam como estão. Confira o preço de cada peça nova antes de vender.
- **Vários caixas na mesma rede, por Wi-Fi ou cabo**
  1. No computador novo, na primeira vez que o Rustinho abrir: **"Já uso o Rustinho em outro caixa da loja: juntar este computador"**. Ele mostra o **código deste computador**.
  2. Em um caixa da loja, abra **Configurações › Simultaneidade › Caixas**. Marque **Trocar dados com os outros caixas** e toque em **Salvar sincronização**. Em **Segurança dos caixas**, o gerente digita o código e o nome do caixa novo, toca em **Gerar convite** e confirma com a senha.
  3. No computador novo, digite o convite e toque em **Entrar na loja**. Aguarde a chegada dos dados antes de começar a trabalhar.
  4. Use a mesma versão em todos os caixas. Sem rede, evite fazer a mesma operação em dois lugares. Quando a rede voltar, confira as diferenças antes de corrigir estoque ou dinheiro.
  - Sem outro computador da loja funcionando para gerar o convite, o gerente pode **aprovar este mesmo computador**, com a senha dele, em Configurações → Simultaneidade → Caixas.
  - Os caixas se acham sozinhos. Se a rede não deixar, digite o endereço do outro caixa (aparece em Configurações).
  - A troca é protegida. A instalação comum usa as portas TCP 47810 e UDP 47811. O portátil usa TCP 47820 e UDP 47821 e só troca dados com outro portátil.
  - Se dois caixas alterarem o mesmo cadastro sem receber a mudança um do outro, confira **Assistente de XML › Duplicatas › Diferenças entre caixas**. O estoque soma os movimentos dos caixas. Uma contagem repetida pode exigir uma nova conferência.
- **Impressão A4:** o Rustinho cria um PDF e abre no visualizador de PDF, de onde se imprime com Ctrl+P. Em Configurações dá para mandar **direto para a impressora padrão**. Endereço e telefone da loja (em Configurações) saem no comprovante e no orçamento.

## Buscar no Início

Digite pelo menos dois caracteres. Toque nas pílulas para escolher onde procurar. Cada bloco mostra o total encontrado e até cinco resultados. Toque em uma linha para consultar o item ou em **Ver todos** para abrir a lista com a mesma busca. A seta de voltar recupera a busca e a posição na lista.

- **Peças**, **Oficina**, **Compras** e **Fornecedores** começam ligadas. Você também pode ligar **Clientes**, **Orçamentos**, **Vendas**, **Encomendas**, **Receber**, **Devoluções** e **Rascunhos**.
- **A pagar** e **Cheques** começam ligadas para quem já tem acesso ao Financeiro. Se a loja restringiu o acesso, toque na pílula para pedir a senha de gerente no abismo. Se o acesso terminar, os blocos somem.
- **Enter na barra** abre a lista do primeiro bloco com resultados. Se o código identificar exatamente uma peça, o Rustinho abre a ficha dela, mesmo com **Peças** desligada. Isso também vale para o leitor de código de barras.
- **Oficina** encontra a ordem pela placa, veículo, cliente, mecânico, previsão ou telefone. Vale o telefone anotado na ordem ou o celular atual do cliente. Para procurar pelo número exato, digite `os 123`.
- **Compras** encontra o fornecedor, a peça, a chave ou a data de emissão da nota. Para procurar pelo número exato, digite `nf 123`.
- **Vendas** mostra as concluídas primeiro e depois as canceladas. Você pode procurar a data que aparece na linha. Abrir a venda permite consultar antes de escolher uma troca ou devolução.
- **Rascunhos** tem a mesma busca no Início e na própria tela. Procure por título, tipo, conteúdo ou data em que guardou. Só aparecem os rascunhos que você pode consultar.
- **Ir para** aparece depois dos resultados quando você digita o nome de uma função ou configuração. Por exemplo, **Etiquetas** abre a tela de etiquetas e **Sangria** abre o Caixa. O atalho não movimenta dinheiro nem imprime nada. **Backup** mantém os pedidos de senha da tela. A seta volta à mesma busca.
- Para mover uma pílula no Início ou um filtro em Peças, arraste até a posição desejada ou use **Alt + seta** com o foco nela. **Ordem padrão** restaura a sequência. O Rustinho lembra as escolhas por pessoa e por computador.
- No Início, **No mínimo** e **Sem estoque** funcionam mesmo com a busca vazia ou **Peças** desligada. Eles começam desligados em cada nova visita.
- Com dois filtros de peças ou mais, escolha **Combinar** para refinar a lista ou **Em blocos** para ver cada grupo separado. Uma peça que atende a dois filtros aparece no primeiro deles. No Início, o bloco geral de Peças pode mostrar a mesma peça.

As palavras podem vir em qualquer ordem. Em Oficina, por exemplo, digite o nome do carro e o do cliente juntos. Para procurar uma data, use `dd/mm`, `dd/mm/aaaa` ou `mm/aaaa`. Sem ano, a busca inclui todos os anos, com os mais recentes primeiro.

## Corretor nas buscas

Em **Configurações › Corretor**, escolha os idiomas e ligue ou desligue **Corrigir e sugerir palavras**. Nas barras de busca, o Corretor pode sugerir palavras a partir de três letras. Para aceitar, clique na sugestão. Pelo teclado, no fim do texto, pressione **→**, escolha com **←** ou **→** e confirme com **Tab**. A busca mantém o que você digitou até você aceitar. Códigos de barras, internos e de fornecedor passam sem correção. O Corretor não atua nas senhas.

## Atalhos

| Tecla | O que faz |
|---|---|
| F11 | No Início e em Peças, leva o cursor à busca da tela. Se pediu senha para ligar A pagar ou Cheques no Início, cancela o pedido e volta à barra. Nas outras telas, feche a janelinha antes de usar F11 para buscar uma peça. |
| F2 | Nova peça (na lista) / Salvar (no cadastro, usuários e configurações) |
| Enter | Abrir a peça escolhida / confirmar |
| ↑ ↓ | Andar na lista de peças enquanto digita a busca |
| Esc | Fecha primeiro a sugestão do Corretor ou a janelinha aberta. No Início, limpa a busca e volta às funções. Nas outras telas, volta um passo. Em Usuários, salve as alterações antes de sair. |
| F2 em Compras | Importar XML |
| F2 numa compra | Lançar no estoque |
| Enter | Também aperta o botão que está em foco |
| F2 no Vender | Receber |
| F6 no Vender | Salvar como orçamento |
| Esc no Vender | Voltar, mesmo com texto na busca. Se houver uma venda em andamento, escolha entre anotar e descartar. |
| F12 | Abrir ou fechar o olho de Hórus. Revelar dados protegidos exige senha de gerente. |
| F2 nas Etiquetas | Imprimir |
| F2 na Oficina | Nova OS (dentro da OS: salvar) |

## Onde ficam os dados

| Sistema | Banco de dados | Backups |
|---|---|---|
| Windows | `%LOCALAPPDATA%\Rustinho\rustinho.db` | `%LOCALAPPDATA%\Rustinho\backups` |
| Linux | `~/.local/share/rustinho/rustinho.db` | `~/.local/share/rustinho/backups` |
| Android (fora desta versão) | dentro do app (só ele vê) | dentro do app |
| Portátil (ZIP de teste) | `dados\rustinho.db`, na pasta do `rustinho.exe` | `dados\backups` (só dentro da pasta) |

**Para começar outro teste, mantenha a pasta atual intacta.** No Windows, extraia o ZIP em uma pasta nova. No Linux, escolha uma pasta vazia para o primeiro uso e indique esse mesmo caminho em `RUSTINHO_DADOS` toda vez que abrir o AppImage. Sem essa opção, o Linux usa a pasta acima ou a pasta `rustinho` dentro de `XDG_DATA_HOME`, se definido.

### Novo na versão 0.9.20

- **Laya** ajuda a encontrar peças sem usar a internet. Aprende com escolhas feitas nas buscas deste computador e com itens de XML já identificados. As sugestões não alteram o estoque, o preço nem o cadastro.
  - **Nas buscas de peças**, a lista aparece primeiro. Depois, o Laya pode mudar a ordem e acrescentar peças parecidas quando há poucos resultados. Quando há um código exato, a ordem é mantida.
  - **No assistente de XML**, confira a sugestão “Parece a peça…” e toque em **É esta** se for a peça certa.
  - Em **Configurações › Laya**, ligue ou desligue a ajuda nas buscas e no assistente separadamente. **Seguir o computador** vem ligado. Se a leitura das descrições puder demorar, o Rustinho compara só as palavras. Desligue essa opção para usar a leitura mesmo quando demorar, nas funções em que o Laya estiver ligado.
- **Lista de peças: filtros e ordem.** Ficam embaixo da busca e podem ser usados juntos.
  - **Mostrar inativas**, **Preço à mão**, **No mínimo** e **Sem estoque** mostram ao lado a quantidade do cadastro inteiro. Para montar uma lista de compras, ligue **No mínimo** e **Sem estoque**.
  - **Modificado/incluso por último** e **A-Z** escolhem a ordem. Com os dois ligados, a lista se divide em blocos **Por dia**, **Por entrada** ou **Os dois**, e cada bloco fica em ordem alfabética.
  - **Limpar filtros** aparece por cima da lista enquanto houver um filtro ligado.
- **Código do fornecedor na ficha da peça.** No cartão **Peça**, confira os códigos que vieram das notas de compra. Para cadastrar à mão, escreva o nome do fornecedor e o código. Use **+** para acrescentar outro fornecedor. Também dá para tirar um código que já estava salvo: só a ligação com a peça sai, e o fornecedor continua no cadastro.
- **Vender com o caixa fechado.** O botão principal mostra **Abrir caixa**. Depois de abrir, ele volta a mostrar **Receber**.
- **Devolução de venda com cheque encerrado por acordo.** Se o cliente acertou um cheque devolvido por um valor menor, esta versão ainda não aceita a devolução das peças dessa venda. O aviso mostra o motivo e o valor do acerto.
- **Configurações para todos.** Impressão, Aparência, Corretor, Laya e Sobre abrem sem senha de gerente. Em **Impressão**, salve as alterações. O recado no pé da folha vale para a loja toda. Para acessar as partes restritas, toque em **Senha do gerente**.
- **Início:** ícones novos: Compras (sacola), Oficina, antes Ordens de serviço (carro), e Painel (velocímetro). O nome de quem entrou aparece inteiro também na Cerejeira: quando é comprido, o ramo de flores dá lugar a ele.
- **Botões e pílulas:** os botões têm a forma de pílula. As pílulas de escolha funcionam pelo teclado: **Tab** chega na escolhida, as **setas** andam, **Início** e **Fim** vão às pontas, e **Enter** ou **Espaço** escolhe. Andar por elas não troca a escolha, nem o valor, nem o vencimento. Nos prazos do crediário, um número digitado ali vai para **Parcelas**; nos dos cheques, para o **Nº do 1º cheque**, quando ele ainda está vazio (um número já escrito não ganha um algarismo a mais). Nas outras pílulas, digitar um número não muda nada.
- **Cód.não-GTIN:** o selo da peça não é mais verde: tem a cor clara dos outros selos.
- **Janela estreita ou baixa:** no Estoque, o alto da tela sobe junto com a lista, e a lista ganha a altura toda. Quando não há nada para mostrar, a explicação aparece inteira.
- **Salvar em Configurações.** O **F2** salva a parte que você está vendo. Ao sair, **Salvar** tenta gravar as partes alteradas em sequência. Se uma falhar, o Rustinho para nela e informa o que falta salvar.
- **Backup na dev.4** reconhece as cópias mesmo ao revezar pen drives. As cópias da dev.3 ficam fora da limpeza automática. Depois de mais de 7 dias sem backup ou se houver uma cópia com data futura, o Início avisa o gerente para conferir o relógio e retomar a limpeza.
- **Painel:** a pílula acesa é sempre a do período dos números que estão na tela. **Escolher datas** abre as datas e só acende quando os números das datas escolhidas aparecem; tocada de novo, fecha as datas sem apagar o que foi escrito.
- **Importar cadastros por XML** (antes, "Trazer cadastros pelo XML"; o botão **Importar XML** em Peças, Clientes e Fornecedores): três passos, um por vez: **escolher** os arquivos, **ler** e a **prévia**.
  - **Lendo:** mostra quantos arquivos já foram lidos. O Rustinho continua respondendo: a seta e o **Esc** voltam à escolha na hora, e nada foi gravado.
  - **Prévia:** um quadro com o que cada cadastro traz de novo e o que já existe. Toque numa linha (ou **Espaço**) para deixá-la **de fora**: ela fica de fora também se a prévia for refeita. Nas peças já cadastradas só entram o código de barras (GTIN) e o código do fornecedor, e a linha diz quantas são e o nome das primeiras (até seis). Só o **Cadastrar** grava.
  - **Pendências de identificação:** a outra aba da mesma janelinha, com o número das que esperam por você. São os itens das notas que o Rustinho não reconheceu. Depois de cadastrar, se sobrou algum, ela abre sozinha. Toque num item e escolha:
    - **Associar** a uma das peças parecidas, ou a outra que você procura em **Escolher peça existente**;
    - **Usar dados do XML** para cadastrar uma peça nova, já com o nome, o código, a unidade e o código de barras da nota. Se o código que você escreveu já é de outra peça, o próprio campo diz de qual, e nada é gravado. O código de barras que você apagou não volta, e um código da nota que já é de outra peça não entra na nova;
    - **Descartar**, com o motivo e a senha do gerente (quem já entrou como gerente não digita a senha). O item continua na nota de compra.
  - **Início › Assistente de XML** fica sempre à vista de quem tem acesso a Peças. Em **Peças**, o botão **pendências XML** aparece só quando há itens a conferir. O aviso do Início volta em 45 minutos se ainda houver pendências.
  - A aba da importação também tem **Abrir assistente**. Em **Ver o que foi feito**, abra um lote para conferir se ainda é possível desfazê-lo. Em **Duplicatas › Diferenças entre caixas**, resolva as disputas de códigos entre caixas. Juntar peças e o que envolve dinheiro pedem a senha do gerente.
  - **Rascunhos.** A lista de arquivos escolhidos, o que ficou de fora e o que você escreveu nas pendências vão para os **Rascunhos**. No **Continuar**, o Rustinho volta à mesma aba, pede a senha do gerente outra vez, diz o nome dos arquivos que não estão mais no lugar e lê os outros de novo. Se um item em que você escreveu passar a esperar o gerente, o que você escreveu continua guardado, caso ele volte; se outro caixa já o resolveu, a lista diz isso quando você voltar a ela.
- **Olho de Hórus.** Clique no olho, use **F12** ou chegue até ele com **Tab** e pressione **Espaço** ou **Enter**. Os dados comuns aparecem sem senha. Para revelar o que a loja restringiu ao gerente, como custos, resultados, comissões ou dados do Financeiro, digite a senha no abismo, mesmo se o gerente já entrou no Rustinho.
  - Se cancelar, os dados comuns continuam visíveis. No Financeiro, os nomes do fornecedor e de quem assinou o cheque continuam à vista. Com a proteção ativa, o número do cheque também fica fora da busca.
  - Após 15 segundos sem usar o teclado ou o mouse no Rustinho, só os dados protegidos voltam a ficar cobertos. O olho avisa nos últimos 5 segundos. Para revelar de novo, feche e reabra o olho. Fechar nunca pede senha.
- **O abismo** é o vão preto que se abre na tela do computador. É ali que ficam os avisos, as escolhas, as fichas e as perguntas, de dia e de noite. A janelinha abre perto de onde você clicou. Enquanto ela espera sua resposta, o restante da tela fica à vista e não recebe cliques. Se faltar espaço, role dentro do vão. Em uma janela baixa demais para abrir o vão, a janelinha aparece no meio da tela e os avisos ficam no alto.
  - **Aviso rápido** some sozinho em 5 segundos no Início e em 10 segundos nas outras telas. Um clique em qualquer parte do vão fecha os temporários que estão à vista.
  - **Erro, aviso com botão ou aviso que volta em 45 minutos** sai um de cada vez. Clique na frase da pílula que quer dispensar. As outras ficam. Para fazer o que o aviso propõe, clique no botão. Se houver mais avisos, use a roda do mouse ou arraste a lista.
  - **A seta no canto de cima à esquerda** aparece só no que é fixo, como a guia, o modo seguro e as janelinhas. Volta um passo por vez. Se você abriu uma escolha dentro de uma ficha, a seta fecha a escolha e devolve a ficha com o que você escreveu. Ao ver os detalhes de um aviso, a seta volta ao aviso. Para voltar de uma janelinha pelo teclado, use **Esc**.
- **Avisos do Início** voltam para quem os dispensou depois de **45 minutos**, mesmo que feche e abra o Rustinho. Se estiver atendendo alguém, eles esperam você voltar ao Início. O que já foi resolvido sai sozinho.
  - Para rever antes da hora, clique na **luzinha do Início**. Ela acende quando há avisos dispensados que ainda valem.
  - Depois de uma queda de luz, **Continuar** volta ao trabalho guardado; **Agora não** deixa ele nos **Rascunhos**.
- **"Guardado às" e "Não salvo":** não ficam mais parados no alto da tela. Agora são avisos, junto dos outros, e passam sozinhos em 10 segundos. **Não salvo** aparece na primeira mudança de uma ficha, e **Guardado às**, com a hora, entra no lugar dele quando o rascunho está mesmo guardado. Para não atrapalhar quem digita, cada trabalho avisa uma vez só: o Rustinho continua guardando a cada pausa, sem avisar de novo. O dia e a hora da última vez ficam nos **Rascunhos**. Se não der para guardar, o aviso diz isso e fica até você clicar nele. Na janela muito baixa, sem lugar para os avisos, os dois continuam no alto.
- **A guia** explica no abismo o que falta e acende o campo ou botão na tela. Quando falta mais de um dado, siga um passo de cada vez. Use a seta para desistir e voltar ao que estava fazendo. Se tiver algo por salvar na tela que vai fechar, leia a pergunta antes de sair.
  - **Caixa fechado** ao receber uma venda ou uma conta? Conte o troco na gaveta, informe o valor no próprio vão e clique em **Abrir caixa**. Confira o recebimento antes de concluir.
  - **Falta só o CNPJ ou o estado da loja?** Preencha ali e clique em **Salvar**. Se preferir, use **Abrir a tela** para levar o que já digitou ao Caixa ou às Configurações.
  - **Senha do gerente** também é pedida no abismo. Confira o que está autorizando. A senha para consultar uma tela não autoriza uma gravação. Se precisar, o Rustinho pede de novo. A senha não acompanha o que você leva para outra tela.
- **Modo seguro** significa que o Rustinho encontrou um problema nos dados deste caixa. **Pare de vender e receber nele.** Você pode entrar e consultar, mas as gravações e a troca de dados estão paradas. Sozinho, o aviso fica no pé da janela. Se abrir uma janelinha, ele acompanha o conteúdo no mesmo vão. A seta volta sem tirar o aviso.
  - Chame o gerente. Depois de entrar, clique em **Restaurar um backup**. A guia leva a **Configurações › Simultaneidade › Backup**. Confira a data e o caixa da cópia. Se ela estiver em um pen drive, use **Abrir outro arquivo**.
  - Anote o que ainda não salvou. A cópia dos dados com problema fica só para o suporte e não serve para desfazer a restauração. Se tiver dúvida, chame o suporte. Para prosseguir, clique em **Restaurar**, confira a pergunta e clique em **Continuar**. O Rustinho pede a senha de um gerente.
  - Depois da restauração, clique em **Fechar o Rustinho** e abra o programa de novo. Ele confere os dados ao abrir. Só volte a trabalhar nesse caixa se o aviso tiver sumido.
- **Compras.** A própria tela mostra o que ficou parado e como resolver. Há avisos de arquivos que esperam a importação (**Importar agora**), arquivos que não entraram (**Ver os motivos**), notas de outro CNPJ (**Ver as notas**) e notas que esperam a conferência da autorização (**Conferir**). A frase não some com um clique nem com o tempo: só quando não sobra nada para fazer.
- **Vender com avisos abertos, ou em janela baixa:** o total e o **Receber** ficam sempre inteiros à vista. O cliente e o desconto rolam, e o **Salvar como orçamento** vai para o fim deles se faltar lugar.
- **Receber:** a conta do cliente abre e rola do mesmo jeito com poucas ou com muitas parcelas, e o número da parcela (**2/14**) aparece sempre inteiro. Receber uma parcela, mostrar as pagas ou mudar o tamanho da janela não tira você do lugar da lista.
- **Listas em dia.** Encomendas, Mais vendidos, A pagar, Cheques e o Histórico em **Configurações › Simultaneidade** podem ser atualizados quando chegam mudanças de outro caixa. Com uma janelinha aberta, a lista espera você terminar. Se o gerente liberou a consulta com a senha, as listas de A pagar, Cheques e Histórico esperam você mexer nelas. A autorização pode vencer enquanto a tela está parada.

### Novo na versão 0.9.19

- **Backup na dev.4.** O Google Drive continua desligado. Guarde uma cópia fora do computador. No portátil, copie o arquivo de backup para um pen drive depois de conferir o resultado. Na primeira tela de um computador novo, use **Restaurar de um pen drive ou outra pasta**.
- **Contas de gerente e código de recuperação:**
  - A loja não depende mais de um computador principal. Não existe mais "senha da rede". Um computador novo entra pelo **convite**, que um gerente gera num caixa com a **troca de dados ligada**.
  - Cada gerente tem conta e senha próprias. Quem cria a loja recebe um **código de recuperação** pessoal. Anote o código e guarde-o longe do computador.
  - **Esqueci minha senha** na entrada permite ao gerente criar outra senha com o nome do cadastro e o código de recuperação. Para renovar o código, vá a **Configurações › Loja › Minha senha › Gerar código novo**. Guarde o novo código assim que aparecer.
  - Se perdeu a senha e o código, peça a outro gerente que abra seu cadastro em **Usuários** e escolha **Perdeu a senha e o código**. Uma senha ou um código antigo ainda pode abrir um backup feito quando valia.
  - Cada conta de gerente permite **20 mudanças**, entre elas trocar a senha, renovar o código e criar outro gerente. Confira quantas restam antes de confirmar. Quando acabam, a pessoa ainda pode entrar com a senha atual.
- **Regras do dia a dia (decisões do dono, 24 e 25/11/2026):**
  - **Olho de Hórus:** com o olho fechado, somem o custo, o % de lucro (com os títulos deles), os valores das telas de
    resultados e os saldos e totais do Caixa. O preço de venda continua à vista e, na ficha da peça, sobe para o lugar
    do custo. O olho só muda o que aparece na tela e nunca atrapalha o fechamento do caixa.
  - **Sair:** o "Trocar usuário" saiu do Início. Para outra pessoa assumir o caixa, use **Sair** na tela de
    **Usuários**. O Rustinho continua aberto e cada venda fica no nome de quem a fez.
    Quem não é gerente pode sair sem pedir autorização. Se a tela estiver restrita, toque em
    **Mexer nos usuários (senha do gerente)** para criar ou desativar uma conta.
  - **Enter sem susto:** no Receber da venda, o Enter num valor não conclui a venda: ele passa para o próximo valor
    já preenchido ou, depois do último, para o botão **Concluir venda**, e outro Enter conclui (um Enter a mais). No
    fechamento do caixa, o Enter no dinheiro contado não fecha: **Fechar e imprimir** mostra o contado, o esperado e a
    diferença e pede a confirmação.
    - As perguntas de descartar com o botão **Anotar** ("Descartar alterações da venda?", "Descartar o pagamento?")
      abrem com ele escolhido: o Enter guarda nos Rascunhos, para terminar depois. Nas Configurações, o botão escolhido
      é o **Salvar**.
    - Nas perguntas com o botão vermelho e outro para ficar (**Continuar editando**, **Ficar nesta tela**), o Enter
      fica. Só com o botão vermelho, o Enter volta, como a seta, sem fazer nada.
    - **Atenção:** o Enter aperta o botão em que você estiver. Se o Tab chegar ao **Descartar**, o Enter descarta. E nas
      perguntas que pedem o **motivo** (estornar, cancelar, tirar), o Enter depois de escrever o motivo já confirma.
  - **Pelo teclado:** em Trocas e em Encomendas, o Tab chega a cada linha e mostra os botões dela (sem o mouse).
  - **Fechar o caixa:** o valor esperado na gaveta aparece antes da contagem, também com o olho fechado.
  - **Só o gerente**, com o registro no histórico:
    - ligar ou desligar a troca de dados;
    - mudar o limite de crédito do cliente;
    - criar uma unidade fracionada;
    - mudar o CSOSN da peça;
    - mudar o desconto máximo ou a comissão da peça;
    - descartar uma pendência do XML.

    Quem não é gerente recebe o pedido da senha do gerente, como no preço de venda.
  - **Custos.** A permissão para ver os custos na ficha de peças e serviços é separada da permissão para ver os
    resultados da loja. Confira as duas em **Configurações › Gerente**.
  - **Crediário:** se o cliente paga uma parcela atrasada em duas vezes, a multa e os juros não são cobrados de novo
    no segundo pagamento. Daí em diante, só os juros dos dias seguintes, sobre o que falta.
  - **Desconto da venda.** O Rustinho divide o desconto entre os itens e verifica o limite de cada um. Para passar do limite, peça a senha de um gerente.
  - **Bonificação:** uma compra com custo zero não muda o custo da peça.
  - **Comissão:** fecha só até ontem. As vendas de hoje ainda podem entrar; na tela, **Ver até ontem** mostra o
    período que dá para fechar. A devolução feita depois de fechada a comissão desconta no período em que foi feita,
    e o período fechado não muda.
  - **Venda cancelada depois do fechamento do caixa:** continua no dia em que foi feita, e o fluxo de caixa mostra o
    cancelamento à parte, no dia dele.
  - **Pendências do XML:** dá para descartar uma pendência, com o motivo, que fica no histórico. Descartar um
    rascunho de compra fecha as pendências dele.
  - **Importar cadastros por XML:** a prévia só precisa ser refeita se mudarem peças, pessoas ou códigos. Uma venda no
    meio do caminho não atrapalha mais.
  - **Histórico do cadastro:** quando o telefone, o celular, o e-mail ou o endereço (CEP, rua, número, complemento,
    bairro) mudam, o histórico guarda só que mudou ("Telefone alterado", "E-mail alterado"...), sem o dado antigo nem
    o novo. A cidade e a UF continuam com o antes e o depois. O que já estava no histórico fica como estava.
  - **Segunda via do recibo do crediário:** sai com o cadastro **de hoje** do cliente. Se o endereço ou o nome mudaram
    depois do pagamento, a segunda via mostra o novo.

- **Como guardar o trabalho em andamento**
  - Enquanto você preenche uma ficha de peça, um cadastro de cliente ou fornecedor, uma venda no carrinho, um recebimento de crediário, uma ordem de serviço ou a conferência de uma compra, o Rustinho guarda sozinho o rascunho neste computador (senhas nunca são guardadas). Aparece **Guardado às HH:MM** quando está mesmo guardado.
  - Se o trabalho for interrompido, entre com o mesmo usuário e consulte **Rascunhos**. Confira o que ficou guardado antes de continuar. Retomar o rascunho não conclui uma venda, um recebimento ou um cadastro. Se a operação já terminou, confira o resultado antes de tentar de novo.
  - Se o cadastro que você estava mudando foi mudado por outro computador nesse meio-tempo, o Rustinho mostra a diferença antes de salvar.
  - **Cada um vê os seus rascunhos.** O gerente só vê que existem rascunhos de outras pessoas, sem abrir. Se a pessoa foi **desativada**, o gerente pode abrir, concluir ou descartar o rascunho que ela deixou, com a senha do gerente, e isso fica no histórico.
  - **Rascunhos antigos e backup.** Um rascunho parado há mais de 30 dias aparece como **abandonado**. Ele continua guardado. O backup inclui os rascunhos. Ao restaurar em outro computador, confira também os rascunhos do computador anterior antes de descartar qualquer um.
  - **Fechar no meio de uma operação:** se você fechar a janela enquanto o Rustinho lê arquivos, faz um backup ou confere uma senha, ele diz o que está fazendo e deixa você esperar ou sair. Se houver mudança ainda não salva nas Configurações, ele pergunta antes de sair.
- **Dois Rustinhos no mesmo computador.** Use pastas de dados separadas e deixe a troca de dados desligada na loja de teste. Se as duas lojas tentarem usar a mesma porta de rede, a segunda fica sem trocar dados. Feche a outra cópia e, em **Configurações › Simultaneidade › Caixas**, toque em **Tentar de novo**.
- **Colar e Copiar nos campos:** a lupa saiu das barras de pesquisa. As barras de pesquisa e os campos de texto têm **Colar** e **Copiar**. Em senhas não dá para copiar nem colar; dá para colar só o **convite** e o **código do caixa novo**. Se não houver nada copiado, o Rustinho avisa e o campo fica como estava.
- **Importar XML.** Em **Compras › Importar XML**, escolha os arquivos ou toque em **Escolher uma pasta** para incluir as subpastas. Notas de outro CNPJ ficam de fora. Na importação de cadastros em **Peças › Importar XML**, confira na prévia quais notas também vão para **Compras**. Elas ficam em rascunho até o lançamento.

### Novo na versão 0.9.18

- **Lista de peças.** A primeira coluna mostra o código do fornecedor quando disponível. A descrição fica no centro. Na busca por código do fornecedor, confira o código e o nome do fornecedor ao lado da peça. Use **Page Down** e **Page Up** para avançar e voltar na lista.
- **Fiscal → Loja na mesma tela:** quando Configurações › Fiscal precisa do estado e do CNPJ da loja, o Rustinho leva à aba **Loja** sem abrir outra tela por cima. Desistir (Esc) volta ao Fiscal; uma regra de ST ainda não salva continua lá. Salvar só o estado volta ao Fiscal dizendo o que ainda falta.
- **Escolha de arquivos no Linux.** Ao usar **Importar XML** ou **Escolher uma pasta**, o AppImage pode abrir a janela do sistema ou a do Rustinho. Para usar a janela do Rustinho, acrescente `QT_QPA_PLATFORMTHEME=` antes do nome do AppImage no comando de abertura. Mantenha o caminho da sua pasta de dados.
- **Aviso de caixa sem contato:** com a troca de dados ligada, um caixa da loja que não troca dados com este há **24 horas** ou mais aparece no Início como **Atenção**, com a hora da última troca e o que fazer (ver se ele está ligado e na mesma rede, ou retirá-lo da loja). O aviso some sozinho na primeira troca que der certo.
- **Android 12 ou mais novo:** os dados do Rustinho não entram no backup do Google nem na transferência de um celular para outro. O backup da loja é o do próprio Rustinho (Configurações › Simultaneidade › Backup).
- **Operações demoradas:** a trava contra o clique duplo sempre se solta no fim, mesmo quando a operação para com um erro inesperado.
- **Avisos de Duplicatas.** No Início, toque em **Ver** no aviso de diferenças entre caixas ou de códigos repetidos. Para conferir depois, abra **Início › Assistente de XML › Duplicatas**.
- **Senha do gerente pedida por uma notificação:** se quem está usando é caixa, abre uma notificação que leva a uma parte do gerente e desiste da senha (Voltar ou Esc), o Rustinho volta para a tela de antes, em vez de deixar a pessoa em Configurações › Loja.
- **Se a sessão acabar durante a guia**, a frase e a luz saem antes de aparecer a tela de entrada. O aviso do modo seguro continua.
- **Backup no Google Drive na 0.9.18.** Cada computador passou a retirar do Drive apenas as cópias antigas que ele mesmo enviou. Na dev.4, o envio ao Drive está desligado.
- **Conferência do envio na 0.9.18.** O Rustinho conferia se a cópia no Drive era igual à do computador. Se o envio ficasse incompleto, tentava de novo no envio seguinte.
- **Restauração interrompida.** Se o computador desligar no meio, ao abrir o Rustinho termina a restauração só se o banco já tinha sido trocado; se não tinha, nada muda. Se algo der errado depois de trocar o banco (disco cheio, por exemplo), aparece "O backup foi copiado, mas a restauração não terminou. Feche e abra o Rustinho": até fechar e abrir, nada é gravado, a troca de dados fica parada e o backup automático não copia esse banco. O registro "restaurou um backup" na auditoria é gravado junto com o fim da restauração, também quando ela termina ao abrir.
- **Sessão encerrada com uma janelinha aberta:** se a sessão acaba (usuário desativado em outro caixa, backup restaurado) com uma pergunta ou o pedido da senha do gerente na tela, a janelinha fecha junto, sem confirmar nada, e a senha da próxima pessoa vai para o campo certo da tela de entrada.
- **Importar várias notas de compra:** a mensagem final não diz mais que a assinatura digital não é conferida: ela é conferida em toda nota importada (nota sem assinatura válida é recusada).
- **Busca de peças:** as palavras podem vir em qualquer ordem e cada uma pode estar num lugar diferente da peça (por exemplo, "terminal tcf" acha a peça pelo nome e pelo código do fornecedor). O código do fornecedor e o código antigo também são achados pelo começo ("TCF" acha "TCF-01") e com as partes em outra ordem ("01 TCF"). "rg08", "rg-08" e "rg 08" dão o mesmo resultado. Uma palavra de 1 ou 2 letras ou números só é procurada no começo das palavras ("rg" não acha mais "cargo"); com 3 ou mais, também no meio, mas depois das que começam por ela. "1.6" acha "1.6", não "16V". Quando a peça foi achada por um código de fora, o balão diz de onde ele veio (fornecedor ou código antigo). A busca ficou mais rápida em lojas com muitas peças.
- **Temas:** a aparência se escolhe em **Configurações › Aparência**: Dely, Dely noite, Cerejeira e Cerejeira noite (o seletor que esta versão tinha no Início saiu na 0.9.20). No Dely, o botão principal, a linha escolhida e o campo com o cursor ficam em magenta; na Cerejeira, na cor de cereja. Muda na hora e fica gravado neste computador (cada caixa escolhe o seu). Quem usava o fundo cinza ou o preto continua no claro ou no escuro.
- **Campos:** o campo mostra o que está acontecendo: contorno fino quando vazio, mais forte quando preenchido, **na cor do tema** com o cursor, **vermelho com brilho** com erro (a mensagem fica embaixo), apagado quando não pode mudar e **verde com ✓** quando o número confere (CNPJ da loja, CPF/CNPJ de clientes e fornecedores e código de barras da peça). O verde é só um aviso: ao salvar, o Rustinho confere de novo.
- **Código de barras que não é GTIN** (com letras, de tamanho diferente ou com o último dígito que não confere): é aceito e guardado como foi digitado, e a peça ganha o selo **Cód.não-GTIN** ao lado do campo e do nome na lista. O leitor e a busca acham a peça por ele.
- **Unidades de medida em ordem:** na escolha da unidade da peça, a 1ª linha tem as 5 unidades com mais peças ativas; a 2ª, as 5 seguintes, e as que mais venderam nas últimas 24 horas entram pela direita (até 5, a que mais vendeu primeiro); depois vêm todas as outras em ordem alfabética. Cancelamentos e devoluções de vendas dessas 24 horas descontam. No celular, 3 por linha. Criar uma unidade com sigla que já existe ("kg", "KG" ou " KG ") é recusado: "Já existe uma unidade com a sigla 'KG'. Escolha outra sigla."
- **Estoque inteiro:** peça em unidade que não vende quebrado (UN, PC, PAR...) também não aceita vírgula no estoque: no ajuste, no estoque inicial e no estoque mínimo ("UN é contado inteiro (sem vírgula).").
- **Produto ou serviço:** ao trocar o tipo na ficha, o fiscal do outro tipo (NCM, CEST, IPI, combustível de um produto; ISS de um serviço) não vai junto ao salvar. O que foi digitado continua na tela: voltar o tipo antes de salvar devolve tudo.
- **Listas em faixas:** todas as listas de registros (peças, clientes, vendas, contas, parcelas e as outras) alternam a cor das linhas, para não perder a linha na leitura.
- **Seta de retorno e Esc:** no computador, a seta (só o desenho, num vidro roxo) fica no mesmo lugar em todas as telas (no alto, à esquerda, a cerca de 1 cm da borda), e o **Esc faz o mesmo que a seta**; com texto numa busca, o Esc também volta direto. **No celular (Android), não há a seta:** o **botão Voltar e o gesto de voltar** do aparelho fazem o mesmo, e o título sobe para o lugar dela. Na ficha da peça e na do cliente/fornecedor, o "Cancelar" do alto saiu: a seta (ou o Voltar do celular) pergunta "Descartar alterações?" quando há algo não salvo.
- **Enquanto o abismo abre, fecha ou muda de lugar**, um clique pode ser ignorado para não acertar outra linha. Espere a tela parar e clique de novo.
- **Clique logo depois de a lista mudar:** quando uma ação numa linha faz a lista mudar debaixo do ponteiro (por exemplo, "Já pedi" tira a encomenda da lista e a de baixo sobe para o lugar dela), os botões ignoram o clique por 0,4 s, para o 2º clique não marcar a encomenda de baixo. Se a lista não muda, nada é ignorado; a rolagem com o dedo continua normal.
- **"Marcar todas como pedidas"** (Estoque › O que comprar) pergunta antes ("Marcar as N encomendas como pedidas?") e só marca com a confirmação.
- **Início:** dentro da busca, **colar** (à esquerda) e **copiar** (à direita). Na 0.9.20, procure as ordens de serviço em **Oficina**.
- **Etiquetas de peça com código repetido:** a peça que não pode sair agora (o código dela é igual ao de outra) fica na lista **"Não saem agora"**, com o motivo e as opções **Ver duplicatas**, **Abrir a peça** e **Tirar**. Ao voltar de lá, o Rustinho confere de novo e, se já estiver resolvido, a peça volta para a lista das que saem.
- **Transferência entre contas sem conta de destino:** a janela da transferência tem **Cadastrar conta**. Ao salvar a conta nova, a transferência volta com ela escolhida e com o que já estava digitado; nada é transferido sem o clique.
- **Nova OS que não pode virar rascunho** por causa de outro caixa da loja. Ao sair da OS, veja o motivo no abismo. **Ver caixas** leva a **Configurações › Simultaneidade › Caixas** e acende o caixa que precisa de atenção. Na volta, clique em **Salvar rascunho** para guardar. **Sair sem salvar** deixa a OS para trás. Para continuar na OS, use a seta.
- **Celular, toque com o dedo:** botões, campos, caixas de marcar, pílulas e o olho da senha respondem ao toque numa área de pelo menos 48 dp (o tamanho recomendado para o dedo), mesmo os que parecem menores. O desenho é o de sempre; mudam só o seletor de tema (um pouco mais comprido) e as linhas do Fiscal e da DRE (mais altas). No computador nada muda.
- **Celular, compra:** na linha do item ainda sem peça, os botões (Escolher peça, Cadastrar nova, Não lançar) ficam numa linha própria, embaixo do texto, em vez de por cima dele; a lista da compra abre do começo, com os avisos do topo à vista.

### Novo na versão 0.9.15 (correções da auditoria)

- **Lojas diferentes.** Cada loja tem sua própria identificação. Se um computador já tem dados de outra loja, preserve a pasta de dados e peça orientação ao suporte antes de tentar entrar nesta loja. <!-- histórico -->
- **Entrada de um caixa novo.** Na 0.9.15, o Rustinho passou a lembrar de qual loja o caixa estava recebendo os dados, mesmo se fosse preciso reabrir o programa. <!-- histórico -->
- **Autorização.** Até a 0.9.18, o gerente precisava autorizar a mudança da senha da rede. Desde a 0.9.19, um gerente convida o novo caixa. <!-- histórico -->
- **Venda, recebimento, pagamento e os outros lançamentos não se repetem:** se a rede ou o computador engasgar e o mesmo pedido chegar duas vezes, ele é gravado uma vez só. Duas vendas iguais feitas de propósito (o mesmo cliente comprando a mesma peça duas vezes seguidas) continuam sendo duas vendas.
- **Troca de dados que para sozinha:** se uma parte da troca com os outros caixas cair por um erro interno — ou nem conseguir começar, por exemplo porque outro programa está usando a porta da troca de dados —, o Rustinho tenta de novo sozinho, algumas vezes, com uma espera maior a cada vez. Enquanto isso o Início mostra **"A troca de dados não está funcionando"** com o motivo; se voltar, o aviso vira "Troca de dados · teve um problema e voltou sozinha". Se falhar 5 vezes em 10 minutos, ela para de vez e aparece o aviso crítico **"A troca de dados parou"**, com o motivo (as vendas continuam; se for porta ocupada, feche o outro programa; depois feche e abra o Rustinho; se continuar, chame o suporte). Em Configurações › Simultaneidade › Caixas aparece a mesma coisa, em vez de parecer que a troca está funcionando. Com a troca de dados desligada, uma porta ocupada não vira alarme no Início.
- **Conferência dos dados ao abrir.** Se o Rustinho não conseguir conferir o banco de dados, ele também entra em **modo seguro**. Os backups bons ficam guardados. Uma cópia feita do banco com defeito é só para o suporte: o nome dela começa com `rustinho-defeito-`, ela pode estar incompleta, não aparece para restaurar e nunca entra no lugar de um backup bom. O backup automático e o de fechar não rodam no modo seguro. Um banco de **versão anterior** com defeito também é conferido **antes** da atualização: ele não é atualizado nem copiado e abre em modo seguro como está (o Início e Configurações › Simultaneidade › Backup funcionam, para restaurar).
- **Atualização dos dados.** Antes de atualizar uma loja compatível, o Rustinho guarda uma cópia dos dados ou reaproveita uma cópia igual. Se faltar espaço para a cópia, libere espaço e tente abrir de novo. Mantenha também um backup separado.
- **Configurações › Simultaneidade.** Uma autorização de gerente permite consultar Histórico, Caixas e Backup. Isso também vale ao abrir uma dessas partes diretamente. Para gravar, restaurar um backup ou abrir a aba **Gerente**, pode ser necessária outra confirmação.
- **Olho em Receber:** com o Olho fechado, a tela Receber não mostra nenhum valor em reais (totais, clientes, parcelas, recibo). O botão do Olho e o **F12** abrem e fecham sem sair da tela. A cobrança funciona igual com o Olho fechado. De propósito (decisão do dono): o campo onde se digita o valor a receber continua legível (mostra o que se digita, sem mostrar os outros valores); e com uma janela aberta por cima (a de receber, o recibo) nem o F12 nem o botão do Olho mudam nada — o Olho fica como estava.
- **Ordem de serviço:** o número da OS é **de cada caixa** (o Caixa 1 e o Caixa 2 podem ter cada um uma OS nº 1). Por isso a lista, a ficha, os avisos, o histórico do carro e a entrega na venda mostram também o caixa ("OS 1 · Caixa 2").
- **Encomendas:** como a OS, o número da encomenda pode repetir entre caixas que ficaram sem rede (o Caixa 1 e o Caixa 2 podem ter cada um uma encomenda nº 1). Por isso a tela de encomendas, a de comprar, a venda e a lista de compra impressa mostram também o caixa ("Encomenda nº 1 (Caixa 2)").
- **Parcela paga duas vezes, vale usado duas vezes:** se dois caixas sem rede receberem a mesma parcela, pagarem a mesma conta ou usarem o mesmo vale-troca, depois da troca de dados o Rustinho **não apaga nada**: mostra a diferença em **Assistente de XML › Duplicatas › Diferenças entre caixas** (o Início avisa), dizendo quem, quanto, quais operações e em que caixa. O gerente corrige pelo caminho de sempre (estornar o recebimento ou o pagamento que sobrou, ou cancelar pela venda) e a diferença sai sozinha; ou toca em **Entendi** para deixar como está (por exemplo, se devolveu o dinheiro por fora). Isso fica no histórico.
- **Compras.** Descartar um rascunho fica no histórico. Peça autorização a um gerente se o lançamento mudar preços de venda ou se a soma das parcelas diferir do total. Confira a opção **Atualizar o preço de revenda pelo % de lucro de cada peça**.
- **Notas fiscais.** A emissão pelo Rustinho ainda não está disponível.

### Novo na versão 0.9.14

- **Caixa já fechado não muda mais:** cancelar uma venda, estornar um recebimento ou desfazer uma devolução de um caixa que **já foi fechado** não mexe no fechamento daquele dia (ele continua como foi impresso). O dinheiro que sai (cancelamento, estorno) ou volta (devolução desfeita) fica **na gaveta aberta deste computador**, como sangria ou suprimento com o nome da operação ("Cancelamento da venda 12 · Caixa 1 (caixa já fechado)"). Sem caixa aberto, vai para o **Caixa geral** ("Acerto de caixa já fechado"). Pix e cartão não mexem em gaveta. Se a gaveta não tiver dinheiro bastante para devolver, o Rustinho recusa e nada muda. Venda do caixa que ainda está aberto: como sempre.
- **Caixa aberto em outro computador (0.9.19):** a mesma regra vale quando a operação é de um caixa que está **aberto em outro computador**: a gaveta de lá nunca muda (no resumo de lá aparece "Desfeitas depois do fechamento ou em outro computador"); o dinheiro sai (ou entra) na gaveta aberta deste computador ou no Caixa geral. O estorno de um pagamento que saiu da gaveta de outro caixa também volta na gaveta aberta deste computador (sem ela, no Caixa geral).
- **Operação ligada a um registro que ainda espera a troca de dados (0.9.19):** cancelar a venda, estornar o recebimento ou a compra e abater o crediário numa devolução conferem antes os cheques, as parcelas e as contas ligadas. Se algum ainda espera a troca de dados (ou ficou inconsistente), nada é feito e o Rustinho diz qual registro é; faça de novo quando a troca terminar.
- **Rustinho portátil para Windows.** Extraia o ZIP numa pasta nova. Mantenha `rustinho-portatil.txt` ao lado do `rustinho.exe`. Os dados ficam em `dados` e os backups ficam dentro da pasta do portátil. A troca de dados usa as portas 47820 e 47821 e só funciona com outro portátil. Veja o `LEIA-ME.txt` do ZIP.
- **Troca de dados.** A identidade do caixa e outras configurações locais ficam em cada computador. Só as configurações da loja são compartilhadas. <!-- histórico -->
- **Compras:** quando a compra muda o custo e o preço fica, o % de lucro abaixo do custo sai com o arredondamento certo.

### Novo na versão 0.9.13

- **Senhas:** só o tamanho é exigido (na 0.9.13 o mínimo era 4 para todos; na 0.9.19-dev.2 o gerente passou a exigir 8, e na 0.9.19 Beta voltou a 4, com a recomendação de uma senha maior; máximo 128 numa senha nova). Ninguém é obrigado a trocar a senha que já tem.
- **CNPJ com letras** (CNPJ alfanumérico, que a Receita dá desde julho de 2026): aceito nos cadastros, no CNPJ da loja, na busca e nas notas de compra pelo XML (a chave de acesso pode ter letras).
- **Painel → Resultado (DRE):** a DRE gerencial do período (hoje, 7 dias, mês atual, mês anterior, ano ou datas escolhidas), com comparação, pendências, os últimos 12 meses e as despesas por categoria. Toque numa linha para ver os lançamentos que formam o total. **Imprimir** gera o PDF. É um **resultado gerencial estimado**: não substitui a contabilidade nem a DRE oficial.
  - **Pendências** deixam o resultado incompleto, nunca viram zero: peça vendida sem custo, despesa sem categoria (ou categoria sem classificação), conta sem mês de referência, classificação não confirmada, contas mensais fora de um período menor que um mês, nenhum imposto lançado no mês.
  - **Classificar categorias:** em que linha da DRE entra cada categoria (despesa fixa, variável, tributos sobre as vendas, financeira...). A de fábrica é só uma sugestão: **confira com o contador** e marque a confirmação.
  - **Metas:** mensais ou semanais, da loja ou de cada vendedor (vendas líquidas, lucro bruto, margem ou quantidade de vendas), com o realizado e o percentual.
- **Painel → Peças e vendedores:** as peças que mais venderam por quantidade, por receita, por lucro e por margem (separados: vender mais não é lucrar mais) e o desempenho de cada vendedor.
- **Painel → Resumo:** "Vendas" agora são as vendas líquidas (já com desconto); as devoluções aparecem à parte. O lucro do mês vem da DRE: peça sem custo deixa o lucro **incompleto** (antes contava como lucro inteiro). Para o gerente, aparecem também despesas, resultado estimado, média por venda e os avisos.
- **Financeiro › A pagar › Mês de referência:** o mês a que a conta se refere (o aluguel de outubro pago em novembro é de 10/aaaa). Vazio = o mês do vencimento (e a DRE avisa). A comissão fechada já vem com o mês certo.
- **Permissões.** Em **Configurações › Gerente**, o acesso aos resultados da loja, despesas, DRE e metas é separado da permissão para ver e preencher o custo e o percentual sobre o custo na ficha de peças e serviços.
- **Regras da DRE** (detalhes em `docs/DRE-gerencial.md`): venda a prazo entra uma vez, na data da venda; receber a parcela não é receita nova; pagar uma conta não cria outra despesa; compra de mercadoria entra pelo custo quando a peça é vendida; venda cancelada depois continua no mês dela e o cancelamento entra no mês em que aconteceu; taxas da maquininha precisam ser lançadas como despesa.
- **O caixa e os custos.** Quem não tem acesso ao custo na ficha pode cadastrar peças e conferir os custos dos itens na compra. Para uma peça nova, confira o preço calculado a partir do lucro sugerido. O acesso ao lucro e às despesas no Painel depende da permissão de resultados.
- **Preço de venda:** mudar o preço de uma peça já cadastrada (qualquer tabela, a oferta ou o "preço na hora da venda", com custo ou sem), o % de lucro ou o lucro sugerido das tabelas pede a senha do gerente, sempre, e fica no histórico. Quem não vê os custos não vê a conferência dos preços: para voltar a acompanhar a tabela ou mudar o lucro sugerido, um gerente entra e confere. Cadastrar peça nova com preço não pede. Desconto na venda é outra coisa: segue o desconto máximo e as permissões de sempre.
- **Senha do gerente.** A autorização de consulta vale por tempo limitado e termina ao sair da tela. Uma só senha pode liberar a consulta de **Configurações › Simultaneidade**, incluindo Histórico, Caixas e Backup. Para gravar uma operação restrita, o gerente confirma a ação e os dados apresentados. Se os dados mudarem, peça outra confirmação. O caixa continua usando o próprio cadastro.

### Novo na versão 0.9.12

- **Versão 0.9.12:** é a 0.9.11 com a conferência da assinatura digital das notas de compra (veja "Compras pelo XML" e a "Autorização da SEFAZ", acima). O restante do que está descrito na 0.9.11 vale igual. A autorização automática da SEFAZ **ainda não existe**: o gerente confere no portal.

### Novo na versão 0.9.11: gerente, modo escuro e mais segurança

- **Modo escuro.** Na versão atual, abra **Configurações › Aparência** e escolha o modo noite de Dely ou Cerejeira. A escolha vale neste computador. A impressão e o PDF continuam em fundo branco.
- **Gerente e caixa.** Quem configura a loja é gerente. Para uma tarefa restrita, um gerente pode digitar a senha na hora, sem trocar o usuário do caixa.
- **Quem parou de usar o Rustinho:** quem não é gerente e passa 180 dias sem entrar em nenhum computador da loja sai dela: não entra mais e some da lista de entrada. Nada do que a pessoa fez é apagado, e o nome dela continua nas vendas, nas comissões e nos relatórios. Nos 15 dias antes, o gerente recebe um aviso por dia, com o botão **Manter a conta**, que recomeça a contagem. Se a pessoa entrar em qualquer computador, a contagem também recomeça. Gerente nunca sai por falta de uso.
- **Configurações › Gerente.** Confira quem é gerente e quais tarefas exigem autorização. A loja precisa de pelo menos um gerente. Impressão, Aparência, Corretor, Laya e Sobre ficam disponíveis para todos.
- **Senhas erradas:** depois de 5 erros seguidos, o Rustinho espera 30 segundos, mesmo que fechem e abram o programa.
- **Android de 32 bits e celulares com vídeo PowerVR** (como o Moto e6i): as telas são desenhadas pela CPU, porque a placa de vídeo deles trocava as cores e sumia com as letras. A câmera do leitor mostra a imagem em preto e branco, o que basta para o código de barras.
- **Assinatura do APK:** o APK agora tem a chave só da loja. **Quem tem a 0.9.1 ou anterior no celular precisa desinstalar o Rustinho antes de instalar a 0.9.11** (uma vez só; os dados do celular se perdem, então faça o backup antes se precisar).
- **Versões diferentes nos caixas.** Atualize todos os caixas juntos. A dev.3 pode indicar problema de rede se o outro caixa já estiver na dev.4. Confira a versão e o relógio de cada computador. Antes de fechar comissões ou desfazer lançamentos, espere a troca de dados terminar. <!-- histórico -->
- **Proteção dos backups.** Prefira uma senha longa de gerente, como uma frase com pelo menos 12 caracteres. Guarde o código de recuperação longe do computador. Para abrir uma cópia em um computador novo, use a senha ou o código de um gerente que valia quando a cópia foi feita. Neste caixa, a senha atual de gerente também pode abrir a cópia.
- **Assistente de XML › Duplicatas › Diferenças entre caixas.** Quando dois caixas alteram um cadastro antes de receber a mudança um do outro, confira as versões e escolha **Usar a do outro caixa** ou **Deixar como está**. Quando a escolha mexe em preço, limite de crédito, dinheiro, estoque ou usuários, o Rustinho pede a senha do gerente. A escolha segue para os outros caixas. **Manter cadastros e resumos** mantém os dados atuais dos registros indicados. As diferenças que envolvem dinheiro ou exigem uma escolha específica precisam de conferência individual.
- **Peça cadastrada duas vezes (0.9.19):** em **Assistente de XML › Duplicatas › Códigos das peças** aparecem também as peças com o **mesmo código original e a mesma marca** (pode ser a mesma peça cadastrada duas vezes; marca diferente é outra peça). Em cada grupo, toque em **Juntar nesta peça** na que deve ficar. O caixa precisa da senha do gerente. A pergunta mostra o que é diferente entre elas (preços, custo, fiscal, local...) e avisa que não dá para desfazer; se o **fiscal** for diferente, o botão pede a confirmação de que o fiscal da peça que fica está certo. Ao juntar: ficam os dados da peça escolhida; o **estoque** da outra passa para ela (no relatório de estoque, a passagem aparece com a data do último movimento da peça juntada); o código interno da outra vira **código antigo** (a etiqueta velha acha a peça que ficou); os códigos de barras, os códigos dos fornecedores, as aplicações e os equivalentes passam sem repetir; as encomendas não entregues, as compras em rascunho e os orçamentos abertos passam também. A peça juntada sai da busca e não volta a ficar ativa pela ficha. A ficha da peça que ficou diz com quais foi juntada, e o histórico dela inclui o das juntadas. Devolução, cancelamento ou estorno de uma venda antiga da peça juntada entram na peça que ficou.
  - **Com vários caixas.** Se chegarem dados da outra ficha depois, abra **Peças juntadas que ainda precisam de conferência** e toque em **Completar a junção**. Se dois caixas escolherem destinos diferentes, procure **Junção em disputa** em **Diferenças entre caixas**. Confira o nome no botão **Fica em** antes de escolher. O estoque acompanha a peça escolhida. Se duas peças tiverem sido juntadas uma na outra, toque em **Reativar esta peça** na que deve ficar e em **Completar a junção** na outra.
- **Código do fornecedor ligado a peças diferentes em caixas sem rede (0.9.19):** se dois caixas sem rede ligarem o mesmo código de um fornecedor a peças diferentes (ou à mesma peça com quantidades por embalagem diferentes), depois da troca de dados aparece **Código do fornecedor em disputa** em Diferenças entre caixas. Enquanto ninguém escolher, a compra com esse código **não liga sozinha** (o item vira pendência com as duas peças para escolher) e a ficha não muda esse código. Escolha **Usar a do outro caixa** ou **Deixar como está** (a escolha vai para os outros caixas); se for a mesma peça cadastrada duas vezes, **São a mesma peça: juntar** junta as duas, e a disputa acaba. **Manter cadastros e resumos** não fecha essa diferença.
- **Parcela recebida ou conta paga mais de uma vez.** Confira com o cliente ou fornecedor e escolha um só caixa para corrigir. Quando houver uma **compensação pronta**, confira a proposta e o destino do dinheiro antes de tocar em **Fazer a compensação**. Se não houver, confira o recebimento em **Receber** ou o pagamento em **Financeiro › A pagar**. Estorne só o lançamento que sobrou. Se um vale-troca foi usado além do saldo, confira quem ficará responsável pela diferença.
- **Um Rustinho por pasta de dados.** Se o programa já estiver aberto nessa pasta, feche-o antes de abrir outra vez. Não compartilhe a pasta pela rede. Cada caixa usa uma pasta local e troca dados com os demais. Para substituir um computador, faça um backup no antigo, confira o resultado em **Configurações › Simultaneidade › Backup** e guarde uma cópia separada. No novo, use **Restaurar de um pen drive ou outra pasta**.
- **Dados só do usuário:** no Linux e no Android, a pasta dos dados, o banco, o registro de falhas e os backups ficam só para o usuário do computador (outros usuários do mesmo computador não leem).
- **Registros incompletos entre caixas:** em **Configurações › Simultaneidade › Caixas**, cada registro que aponta para algo que falta aparece numa lista, com o que é, desde quando e o que fazer: **espera** (ainda não chegou de outro caixa; resolve sozinho quando chegar), **apagado** (foi apagado em um caixa: abra o registro e corrija) ou **não bate** (não chegou em 24 horas, ou o registro de alterações diz que existe e a tabela não tem: confira os caixas e chame quem cuida do sistema). Os dois últimos aparecem em vermelho e num aviso do Início. Nada é apagado para esconder a diferença.
- **Mesmo orçamento vendido em dois caixas sem rede:** não tem como impedir enquanto os caixas estão desligados um do outro. Quando eles voltam a conversar, **Assistente de XML › Duplicatas › Diferenças entre caixas** mostra as duas vendas; cancele a que sobrou.
- **Mesma peça devolvida em dois caixas sem rede:** também não tem como impedir enquanto estão desligados um do outro (o mesmo quando um devolve e o outro cancela a venda). Quando eles voltam a conversar, se as peças devolvidas passam das vendidas, a diferença **Peças devolvidas a mais** mostra o que cada caixa fez. Se não passam (por exemplo, uma peça de duas em cada caixa), não aparece aviso, porque pode ser o certo: confira as devoluções da venda em **Trocas e devoluções**. O gerente confere com o cliente e as peças na prateleira; se foi uma devolução só, desfaz a que sobrou em **Trocas e devoluções**, e o estoque e o valor se acertam.
- **Compra lançada mais de uma vez.** Se dois caixas sem comunicação lançarem a mesma nota, confira as contas em **Financeiro › A pagar** e quanto de cada peça entrou no estoque. Corrija só o que estiver repetido. Se a nota gerou apenas contas, o estoque não muda. **Antes de estornar**, leia o aviso. Enquanto a diferença estiver em aberto, o estorno retira as entradas dos dois caixas. Ao tocar em **Entendi**, você indica que já acertou o estoque. Depois disso, o estorno considera uma entrada só. Confira o saldo no fim.
- **Mesma compra estornada, mesma venda cancelada ou mesma devolução desfeita em dois caixas sem rede:** cada caixa mexeu no estoque uma vez. Quando eles voltam a conversar, uma diferença avisa o gerente em todos: **Compra estornada mais de uma vez**, **Venda cancelada mais de uma vez** ou **Devolução desfeita mais de uma vez**. Ela diz em que caixas foi e o que conferir: as peças na prateleira e, se houve dinheiro, a gaveta. Nada é desfeito sozinho.
- **Dois avisos da mesma venda:** **Entendi** resolve só o aviso que você leu. O outro continua na lista até você ver, em todos os caixas.
- **Vendas, pagamentos e recebimentos não são reescritos:** cancelar e estornar marcam o registro (quem, quando e por quê) e o valor original continua; a troca de dados não resolve diferença sobrescrevendo dinheiro.
- **Depois de restaurar um backup**, deixe os caixas ligados na mesma rede. Alterações posteriores ao backup podem chegar de novo se estiverem guardadas em outro caixa. O que não saiu deste computador pode faltar. Confira as últimas vendas, os pagamentos e o estoque antes de repetir qualquer lançamento.
- **Dois gerentes decidiram diferente sobre a mesma diferença** (sem rede): vale "Usar a do outro caixa", porque ela grava uma alteração nova feita sobre a que valia; a decisão de manter fica registrada. A lista mostra quem decidiu o quê e qual versão vale agora, igual em todos os caixas.
- **Servidor da troca de dados:** aparelho que conecta e não manda nada espera numa fila e cai em 2 segundos, sem ocupar vaga; cada endereço tem no máximo 2 conexões; o caixa de verdade continua trocando dados mesmo com muitas conexões assim na rede.
- **Tamanho do registro de alterações:** compactar tira os dados das versões velhas, mas guarda o "esqueleto" de cada versão (cerca de 200 bytes), para os caixas atrasados e os backups antigos se acertarem. No teste com 2.000 peças mexidas 10 vezes, uma peça mexida 3.000 vezes e 500 vendas, o banco ficou com 75 MB depois de compactar; um caixa novo recebeu tudo em 13 segundos. Ainda não há limite para o número de esqueletos (fica para quando houver um jeito seguro de apagar).
- **Código interno das peças, sem repetir entre caixas:** cada caixa cria os códigos com um **prefixo que é só dele** (ex.: `C7FG0J2V1WMHG-0001`), mesmo sem conexão com os outros. Não há um caixa que distribui códigos, e não é preciso configurar nada. A busca acha com ou sem o hífen, e os códigos que já existiam continuam valendo. Detalhes:
  - Na peça nova, deixe o **código em branco**: o Rustinho dá o código ao salvar (a tela mostra o previsto).
  - **Código escrito à mão** vale em qualquer caixa, com letras ou só com números. Só não pode ser o código atual ou antigo de outra peça. Como dois caixas sem rede podem escolher o mesmo, ele é conferido quando os dados se encontram: a repetição aparece em **Assistente de XML › Duplicatas › Códigos das peças**. Resolva com **Dar código novo**. Nenhum código é trocado sozinho.
  - **Código parecido** é aceito: com **A-123** numa peça, dá para usar **A123** ou **a-123** em outra. Só que a busca e o leitor não veem diferença entre eles: as duas peças aparecem em **Duplicatas**, e a etiqueta delas não sai até alguém resolver ali.
  - **Backup restaurado:** o caixa passa a usar um prefixo novo, porque não dá para saber até onde o de antes foi usado. Um arquivo ao lado do banco (`rustinho.db.codigos`) guarda até onde o caixa foi; não apague.
  - **Banco copiado inteiro para outro computador (o banco e o `rustinho.db.codigos` juntos, no mesmo caminho):** os arquivos são iguais aos do caixa de origem, então só a **identidade do computador** (a que o sistema dá a ele; o Rustinho guarda só uma impressão digital dela no banco) mostra que é uma cópia. Se a identidade for outra, o caixa **não dá código nenhum**, **não aceita código só de números** e **não troca dados com os outros caixas**, até o gerente usar **Registrar como caixa novo** em **Assistente de XML › Duplicatas › Códigos das peças**. O registro dá ao caixa um identificador e um prefixo novos. Os cadastros feitos na cópia antes do registro recebem código com **Dar código deste caixa a todos os cadastros a definir**. Voltar uma cópia para o computador de origem não tira o bloqueio sozinho. Troca de placa-mãe ou de sistema pode mudar a identidade: o caminho é o mesmo.
  - **O sistema não informa a identidade do computador:** o caixa também não dá código nem aceita código só de números, mas continua trocando dados. Aqui não há botão para usar: chame quem cuida do computador. Quando o sistema voltar a informar a identidade, feche e abra o Rustinho, e o caixa se libera sozinho.
  - **Banco que ainda não tem um computador registrado:** o caixa espera do mesmo jeito, até o gerente confirmar, uma vez só, com **Este é o computador de sempre deste caixa**, no mesmo lugar.
  - **Enquanto o caixa espera:** a peça nova fica com código a definir. O código com letras escrito à mão é guardado, mas fica **esperando a confirmação**. Nos dois casos, venda pelo nome: a etiqueta não sai, e o leitor não acha a peça por esse código. Liberado o caixa, ele dá sozinho os códigos que faltam e confirma os escritos à mão que estiverem livres. Se o código já for de outra peça, use **Dar código novo** em **Duplicatas**.
  - **Códigos repetidos de antes** (ou de duas lojas juntadas) **não são trocados sozinhos.** Em **Assistente de XML › Duplicatas › Códigos das peças** aparecem os códigos que levam a mais de uma peça (também código de barras repetido e o código antigo de uma igual ao de outra), com **Abrir** e **Juntar nesta peça**, para quando são a mesma peça cadastrada duas vezes. Para o código interno há também **Dar código novo** (o código de antes fica guardado: a etiqueta velha ainda acha a peça). Se forem **peças diferentes**, toque em **Abrir** na que está com o código de barras errado. Apague ou corrija o campo **Código de barras**. Se o erro estiver em um código extra, escolha esse código e marque **Retirar**. Toque em **Salvar**. A correção vai para os outros caixas na troca de dados. Uma nota antiga não põe o código de volta nessa peça. As compras e vendas já lançadas ficam como estavam. Enquanto houver repetição, o leitor, a busca e o Enter da venda **mostram as peças e perguntam qual é**. A etiqueta dessas peças não sai até resolver. Um aviso no Início chama o gerente.
  - **Enter na venda:** só entra direto o código exato de uma peça só. Para um nome, o Enter escolhe a peça marcada na lista que já estava na tela; se a lista ainda não tinha aparecido para o que foi digitado, ela aparece e o próximo Enter escolhe.
  - **Código de clientes e fornecedores:** segue a mesma regra, com o mesmo prefixo e a mesma contagem das peças. Os códigos que já existem **não mudam**. Uma pessoa com código repetido continua podendo ser usada e alterada: vendas, débitos e notas usam o cadastro, não o código.
  - **Importar os XMLs das notas do sistema antigo** pode ser feito em qualquer caixa: os códigos da nota são mantidos. O código que o sistema antigo deu a mais de uma peça fica guardado como **código antigo**, e a busca continua achando por ele.
  - No caixa que já tinha peças quando foi feita a primeira conferência dos códigos, o retrato dela fica no fim de **Códigos das peças**: quantas peças havia, o maior código de números, quantos com letras, com zero na frente e repetidos. Nada foi renumerado. Loja nova e caixa que entrou depois não têm esse retrato.
- **Erro grave:** se o Rustinho tiver um erro interno no meio de uma operação, nada mais é gravado até fechar e abrir de novo (as consultas continuam). Confira se a última operação foi gravada antes de repetir.
- **Compras pelo XML:** só entra NF-e de venda do fornecedor para a loja (nada de nota de devolução, complementar ou de outro CNPJ, o CNPJ da loja é necessário para importar). **Assinatura digital:** o Rustinho recalcula o resumo do conteúdo da nota, confere a assinatura RSA com o certificado do emitente e a cadeia desse certificado até uma raiz da ICP-Brasil (as raízes aceitas estão no programa e foram conferidas pelo pacote oficial do ITI), na data de emissão **e** na de recebimento. O certificado tem de ser A1 ou A3 de assinatura, do próprio emitente (mesma raiz do CNPJ). Qualquer mudança no conteúdo assinado (quantidade, valor, descrição...) é recusada. **O que ainda não é provado:** que a SEFAZ autorizou a nota (o protocolo que vem no XML não é assinado): por isso a conferência do gerente antes de lançar (item 8 acima). Também não se confere se o certificado foi revogado depois (precisaria de internet). Compras importadas antes desta versão aparecem com "Importada antes da verificação da assinatura digital" e continuam lançáveis. Os arquivos escolhidos (XMLs soltos, .zip e .rar) têm limite total de 512 MB no computador e 128 MB no celular; uma pasta com arquivos demais para cedo, com aviso.
- **Venda e contas:** no mesmo caixa, impede vender de novo um orçamento já vendido, confere se o cliente ainda existe e recusa quantidades, preços e totais absurdos (acima de R$ 99 bilhões por campo), sem gravar nada pela metade. "1.2.3,45" e "," sozinha não são mais aceitos como número.
- **Registro de falhas.** Os registros de erro ficam em `registro/rustinho.log`, na pasta de dados. Antes de enviar um arquivo ao suporte, confira se ele contém informações da loja.

### Novo na versão 0.9.1: cadastro para qualquer loja

- **Câmera da venda:** o botão de câmera no fim da busca do Vender (e de Peças) voltou a abrir a câmera no celular.
- **Unidade de medida:** o botão ao lado da unidade abre a lista pronta (UN, PC, JG, KIT, PAR, CX, PCT, KG, G, LT, ML, MT, CM, M2, M3...), sem repetidas. Dá para criar a sua ali mesmo (ex.: QD, Quadrado de 10x10). Ao importar XML, as repetidas se juntam sozinhas (PCS e PEC viram PC; KGL vira KG; L vira LT; M e MET viram MT).
- **Venda por KG (ou litro, metro):** as unidades marcadas como "quebrado" aceitam vírgula na venda (`0,350*arame`). As outras vendem só inteiro: o Vender avisa se alguém digitar 1,5 de uma peça.
- **Serviço:** no cadastro, a pílula **Serviço (sem estoque)**: mão de obra, instalação, frete... Entra na venda pela busca, como uma peça, mas não mexe no estoque nem aparece na reposição.
- **Oferta:** em Preços, **Em oferta** com o preço e até quando (sem data, vale até desmarcar). Na venda, entra no lugar do preço da primeira tabela; vencida, volta o preço normal. A busca mostra "oferta" ao lado do preço.
- **Preço na hora da venda:** para o que não tem preço fixo; o Vender pede o preço.
- **Tamanhos e cores:** em produto já salvo, **Tem outros tamanhos ou cores?** cria o próximo (P, M, G; 38, 40; Azul, Preto) copiando tudo, com código próprio e estoque zero. Na ficha, as pílulas da grade mostram o estoque de cada um; toque para abrir.
- **Fiscal para a nota, em pílulas:** ICMS (como antes), **PIS/Cofins** (as tabelas de CST completas, alíquota e natureza da receita), **IPI** (CST, alíquota ou valor fixo, enquadramento e selo) e **Combustível** (código ANP, GLP, gás natural, partida, CODIF, biodiesel, CIDE e origem). No serviço, **ISS** (código do serviço, CNAE, NBS, alíquota, exigibilidade e descrição).
- **Notas fiscais.** A conferência fiscal fica em **Configurações › Fiscal**. A emissão de notas ainda não está disponível.

### Novo na versão 0.9.0: Rustinho no celular (Android, histórico de outra versão)

- **App de Android** (Android 9 ou mais novo, celulares de 64 bits): faz tudo o que o computador faz, com as mesmas cores e pílulas. As telas viram uma coluna só, que se rola como um feed; onde o computador mostra duas partes lado a lado (ex.: Caixa, Compra, Ordem de serviço), o celular mostra pílulas para trocar de parte.
- **Deitado também:** é só virar o celular. Com a tela deitada, os campos ficam lado a lado.
- **Câmera como leitor:** no Vender e em Peças, o botão de câmera no fim da busca lê o código de barras da embalagem ou da etiqueta (EAN, Code 128, Code 39 e QR).
- **Voltar do celular** faz o mesmo que o Esc: volta uma tela. Na primeira tela, fecha o app (o backup é feito antes).
- **Junto com os caixas:** na primeira vez, escolha "Já uso o Rustinho na loja: juntar" e use o convite que um gerente gera num caixa da loja; o celular precisa estar no mesmo Wi-Fi.
- **Backup:** fica no próprio aparelho. Um computador da loja guarda as cópias de todos os dados, os do celular também.
- **XML, zip e rar:** escolha o arquivo pelo seletor do Android (Downloads, WhatsApp, Drive...). No celular não tem "escolher uma pasta".
- **Telas menores no computador:** a janela do Rustinho também se ajeita quando fica estreita.

### Novo na versão 0.8.0: Windows, AppImage, zip e rar

- **Windows 10 e 11 (64 bits).** A dev.4 usa o ZIP portátil. Nas versões com instalador, o menu Iniciar traz a opção **Desinstalar o Rustinho**. Para manter os dados da loja, deixe desmarcada a opção de apagá-los.
  - Para trocar dados no Windows, permita o acesso do Rustinho à rede local da loja. O portátil só troca dados com outro portátil.
  - Impressão direta na impressora padrão (Configurações → Impressão).
  - O Google Drive está desligado nesta versão de teste.
- **Linux.** O AppImage abre sem instalar.
- **Importar XML.** Em **Compras**, **Peças**, **Clientes** e **Fornecedores**, escolha os arquivos XML, uma pasta ou arquivos `.zip` e `.rar` com as notas. Em Compras, confira as notas antes de lançá-las. Cancelamentos e cartas de correção são ignorados.

### Novo na versão 0.7.0: Backup

- **Configurações › Simultaneidade › Backup.** O Rustinho faz uma cópia por dia no horário escolhido (por padrão, às 18h) e outra ao fechar. Se o computador estiver desligado no horário, o programa tenta fazer a cópia na próxima vez que abrir.
- O Rustinho abre a cópia para conferir os dados. Se houver um aviso de falha, guarde a última cópia que deu certo e confira o motivo do aviso.
- **Proteção.** Não há uma senha separada para o backup. Guarde a senha e o código de recuperação do gerente em local seguro.
- **Prazo para guardar as cópias.** Por padrão, são 30 dias. De cada caixa ficam todas as cópias de hoje, a mais recente de cada dia dentro do prazo e, no mínimo, as três mais novas, se houver. A cópia feita antes de restaurar um backup fica pelo prazo escolhido.
- **Na 0.9.20-dev.4.2**, só entram na limpeza as cópias que este computador fez e reconhece naquela pasta. Dá para revezar pen drives no mesmo caminho. As cópias da dev.3 ficam de fora. Se precisar de espaço, confira as cópias antigas antes de removê-las à mão. Guarde sempre uma cópia boa em outro lugar.
- **Limpeza parada** aparece para o gerente no Início se este computador passar mais de 7 dias sem backup ou encontrar uma cópia sua com data futura. Os backups continuam. Confira a data e a hora do computador. Em **Configurações › Simultaneidade › Backup**, toque em **Retomar limpeza** e confirme. A limpeza volta na próxima cópia.
- **Pasta dos backups.** Por padrão, é `backups` ao lado dos dados. No portátil, a pasta escolhida precisa ficar dentro da pasta do Rustinho.
- **O Google Drive está desligado na dev.4.** Para guardar outra cópia fora do computador, copie o arquivo de backup para um pen drive. As instruções a seguir sobre o Drive são de versões anteriores.
- **Google Drive nas versões anteriores**
  1. O recurso usava um programa auxiliar para enviar as cópias.
  2. A conexão era feita pelo navegador, com autorização na conta do Google.
  3. As cópias enviadas ficavam na pasta **Rustinho Backup**. Para continuar os testes na dev.4, mantenha também uma cópia local.
- **Restaurar.** Escolha a cópia na lista ou use **Abrir outro arquivo…**. Confira a data e a loja antes de confirmar. O Rustinho guarda uma cópia dos dados atuais. Não conte com a recuperação de lançamentos mais recentes que só estavam neste computador.
- **Backup atrasado.** Confira o resultado e a data da última cópia em **Configurações › Simultaneidade › Backup**.
- **Compras.** Informe o CNPJ da loja. Uma nota destinada a outro CNPJ não entra como compra da loja. Confira essas notas em **Ver as notas**.

### Novo na versão 0.6.0: Ordem de serviço (oficina)

- **Oficina** (ordens de serviço no Início), com o caminho em pílulas: **Orçamento › Em serviço › Pronta › Entregue**.
  1. **Nova OS** (F2): comece pela **placa**. Se o carro já veio antes (ou está no cadastro de um cliente), o Rustinho preenche o carro, o cliente e o celular.
  2. Anote **o que o cliente falou** e, depois, o **diagnóstico** do mecânico.
  3. Use **Peça ou serviço** para buscar um item cadastrado. Para mão de obra sem cadastro, escolha **Serviço avulso** e informe a descrição e o valor.
  4. **Mecânico**, **previsão** (Hoje, Amanhã, Em 2 dias, Em 1 semana) e observações.
  5. **Cliente aprovou** → **Ficou pronta** → **Avisar no WhatsApp** (mensagem pronta) → **Entregar e receber**: abre o Vender com as peças e a mão de obra, para receber em qualquer forma (dinheiro, Pix, cartão, crediário, cheque ou vale-troca).
  - As peças saem do estoque na entrega. Se cancelar uma venda da ordem, confira o que ainda falta entregar. A ordem pode continuar entregue se as outras vendas cobrirem todos os itens.
  - A OS impressa (A4) tem o carro, o km, o que o cliente relatou, peças, serviços e a linha para o cliente assinar ("Autorizo..." no orçamento, "Recebi o carro..." na entrega). Recado no pé da OS em Configurações → Impressão (ex.: garantia da mão de obra).
  - Carro novo de cliente cadastrado entra sozinho no cadastro dele. Na OS aparece quando o carro já veio antes.
  - No Início, a faixa **Oficina** avisa dos carros prontos e das OS que passaram da previsão.
- **Serviço na venda:** a venda pode ter mão de obra junto com as peças (vem da OS). O serviço não mexe no estoque.

### Novo na versão 0.5.0

- **Olho.** Use o ícone do olho ou **F12** para mostrar ou esconder dados como CPF, CNPJ, custo e saldos. A escolha vale nas outras telas. Ao trocar de usuário, o Rustinho volta a esconder os dados. O preço de venda continua à vista.
- **Painel** (no Início, no lugar de Relatórios), em pílulas:
  - **Resumo:** vendido hoje, no mês (comparado com o mês passado até o mesmo dia) e no ano, lucro do mês, vendas por dia, últimos 12 meses, movimento por hora, como os clientes pagaram, mais vendidos, vendedores e o que há a receber e a pagar. Passe o mouse numa barra para ver o valor.
  - **Clientes:** quem mais compra (30 dias, 90 dias ou 12 meses), quantas compras, a última, a média e se está devendo.
  - **Fornecedores:** de quem a loja mais compra (notas lançadas).
  - **Pagamentos:** o que entra na hora (dinheiro, Pix, débito) e o que entra depois (crédito, cheque, crediário).
- **Trocas e devoluções** (no Início, ou **Devolver ou trocar** na venda):
  1. Ache a venda pelo número do comprovante, pelo cliente ou pela peça.
  2. Digite quantas peças voltam. **Com defeito**: a peça não volta para a prateleira (fica anotado no histórico dela, para a garantia).
  3. A devolução abate primeiro a dívida desta venda no crediário. Para a parte já paga, confira as opções **Vale-troca**, **Dinheiro** e **Pix ou cartão**. Se a venda tiver cheque em carteira, o gerente pode confirmar a devolução do próprio cheque. Confira se ficou diferença a cobrar do cliente e o vencimento.
  4. **Trocar agora** devolve e já abre o Vender com o vale-troca. No **Receber**, o vale aparece em cima e já vem preenchido. Vale maior que a compra: o que sobra continua no vale.
  - **Cheque recusado.** A parte coberta pelo cheque exige pagamento integral. Se houve desconto, outro cheque ou abatimento por devolução, o aviso explica por que ainda não dá para devolvê-la.
  - O valor de cada peça é o que o cliente pagou, já com o desconto da venda. Comprovante de devolução e vale-troca saem em A4.
  - **Já devolvidas:** reimprimir ou **desfazer** (com motivo). **Vales-troca:** os vales com saldo.
  - A devolução sai do Painel, das comissões, dos mais vendidos e do ritmo de venda. Dinheiro devolvido aparece no fechamento do caixa. Venda com devolução só se cancela depois de desfazer a devolução.
  - **Com vários caixas.** Uma devolução ou o lançamento de uma compra pode chegar em partes. Se aparecer um aviso de que os dados ainda estão chegando, aguarde. Se a troca parar, o gerente pode verificar **Configurações › Simultaneidade › Caixas › Pendências da troca de dados**. Leia o aviso antes de **Arquivar**. O que já chegou fica guardado e o restante ainda pode chegar depois.
  - **Cancelar ou estornar.** Confira a operação nos outros caixas antes de repeti-la. Quando o Rustinho já recebeu parte de um cancelamento ou estorno, pode bloquear operações ligadas a ele até chegar o restante. Sem comunicação, um caixa pode ainda não saber o que o outro fez.
  - **Venda que ainda está chegando.** Se faltar parte da venda, espere antes de cancelar ou devolver peças. Se o problema continuar, procure o gerente. Confira também **Assistente de XML › Duplicatas › Diferenças entre caixas** antes de acertar o dinheiro ou o estoque.
- **Etiquetas de preço** (botão **Etiquetas** em Peças, no cadastro da peça e na compra lançada):
  - Folhas A4 de etiquetas adesivas: **65**, **33** ou **21 por folha** (tamanhos das Pimaco A4351, A4356 e A4360).
  - Passe o leitor na peça para somar uma etiqueta, ou digite o nome e Enter. Na compra, já vem cada peça com a quantidade que chegou.
  - **Quantidade:** `2500` e `2.500` valem o mesmo. Cada impressão leva **até 5.000 etiquetas**, somando as peças; acima disso, ou com a quantidade pela metade, o Rustinho avisa, guarda o que foi digitado e espera a pessoa acertar para imprimir.
  - **Peça que não sai agora:** depois de imprimir as outras, ela continua na lista **"Não saem agora"** e nos **Rascunhos**. Nesse caso, as que foram para a impressora deixam a lista, para não saírem duas vezes.
  - **Folha já usada:** clique na primeira etiqueta livre no desenho da folha.
  - Se a peça estiver em oferta, confira **Preço na etiqueta** e escolha o preço normal ou o de oferta. A etiqueta também traz o nome, o código e, quando marcado, o código de barras.
  - **Saiu torto?** Ajuste fino em milímetros (fica guardado).
- **Importar cadastros por XML** (botão **Importar XML** em Peças, Clientes e Fornecedores):
  - **XMLs das notas da loja** (exportados do sistema antigo): trazem os **clientes** e as **peças com o código e o último preço da loja**. Esse preço vale como escrito à mão: as tabelas não mexem nele.
  - **XMLs de fornecedores:** trazem os **fornecedores** e as peças com o custo (o código do fornecedor fica ligado à peça) e o preço do lucro sugerido das tabelas.
  - Selecione arquivos XML, ZIP, RAR ou uma pasta. Informe o **CNPJ da loja** e confira a prévia antes de cadastrar. Em peças já cadastradas, podem entrar o código de barras e o código do fornecedor.
  - Quem já está cadastrado só como **cliente** e aparece numa nota de fornecedor passa a ser também **fornecedor**; quem está só como **fornecedor** e aparece como cliente numa nota da loja passa a ser também **cliente** (0.9.19). A prévia mostra quantos passam, e o histórico da pessoa guarda quando e por quê.
  - Só entram notas com assinatura digital válida. Confira a opção de incluir cadastros e custos de notas de outra empresa ou sem destinatário. Essas notas não entram como compras da loja. Importar cadastros não movimenta estoque nem cria contas a pagar.
- **Configurações** em pílulas: **Loja**, **Vendas**, **Crediário**, **Comissão**, **Impressão**, **Simultaneidade**, **Fiscal**, **Gerente**, **Aparência**, **Corretor**, **Laya** e **Sobre**.
  - **Crediário:** multa, juros ao mês e **tolerância** (dias de atraso sem cobrar nada), com um exemplo calculado na hora.
  - **Vendas.** Ajuste a validade padrão do orçamento e os limites de desconto para peças e serviços. O item que acompanha a tabela usa o limite da loja. Para preço independente, confira **Desconto máximo** na ficha. Se o limite aplicável estiver vazio ou for zero, qualquer desconto exige autorização.
  - **Impressão.** Escolha se deseja imprimir direto, mostrar a prateleira no comprovante e incluir recados no pé do comprovante, do orçamento e da ordem de serviço.
- **Importante com vários caixas:** atualize todos os computadores juntos (a estrutura do banco mudou na 0.5.0 e na 0.6.0; a 0.7.0 não mexe na estrutura).

### Novo na versão 0.4.3: Estoque e encomendas

- **Estoque / Fornecedores › Estoque**, em quatro partes nas pílulas do topo:
  - **O que comprar:** as **encomendas de clientes** que falta pedir (em verde, à parte) e a **reposição do estoque** por prioridade: *Acabou*, *Acaba em N dias*, *Abaixo do mínimo*. Para cada peça: quanto tem, o ritmo de venda (≈ por mês), **quanto comprar**, o custo estimado e o último fornecedor (com o código dele). **Comprar para N dias** muda conforme a demanda (o Rustinho guarda). **Imprimir lista** sai em A4, separada por fornecedor. **Já pedi** marca a encomenda como pedida.
  - **Encomendas:** *Falta pedir → Pedida → Chegou → Entregue*. Cada linha mostra se está **paga**, se **falta** parte (sinal) ou se **paga na entrega**, e o próximo passo: **Já pedi**, **Chegou**, **Avisar** (abre o WhatsApp com a mensagem pronta), **Vender** ou **Entregar**. **Nova encomenda** para quem paga quando a peça chegar (peça cadastrada ou só a descrição).
  - **Mais vendidos:** 30 dias, 90 dias ou 12 meses, por valor ou por quantidade, com lucro e **curva ABC** (A = as peças que fazem 80% do faturamento).
  - **Parados:** peças com estoque que não vendem nem entram há mais de **180 dias** (dá para mudar), com o **dinheiro parado** pelo custo.
- **Encomendar na venda:** peça sem estoque no carrinho mostra **Encomendar?**. Marcado, a venda pede o cliente cadastrado. No Receber, **Resto na entrega** deixa o que falta do sinal no crediário.
- **Chegada pela compra:** ao lançar a nota (XML), as encomendas daquela peça passam sozinhas para **Chegou**, as mais antigas primeiro. A faixa **Encomendas** do Início lembra de avisar o cliente e do que falta pedir.
- A sugestão olha as vendas dos **últimos 90 dias**. Venda de encomenda não entra no ritmo, e a peça que chegou para um cliente fica guardada para ele.
- O histórico mostra a data e a hora das movimentações e quem as registrou.

### Novo na etapa 4 (parte B): Financeiro

- **Financeiro** (no Início), em cinco partes escolhidas nas pílulas do topo:
  - **A pagar:** as contas da loja. As **duplicatas da nota de compra** entram sozinhas ao lançar a compra (dá para desmarcar na tela da compra). Aluguel, energia e o resto: **Lançar conta**, em uma ou mais parcelas. **Pagar** o total ou em parte, com juros ou desconto em reais ou em porcentagem, saindo de uma conta da loja ou da **gaveta do caixa** (vira sangria). Pagamento em **cheque** da loja sai no "bom para". **Corrigir**, **Tirar** e **Estornar** pedem motivo. **Categorias** simples (aluguel, energia, impostos...), que dá para renomear ou criar.
  - **Contas da loja:** o **Caixa geral** (cofre) e os bancos, com saldo e extrato. **Entrada**, **Saída**, **Transferir** (ex.: do cofre para o banco) e **Conferir saldo** (o Rustinho lança a diferença como ajuste).
  - **Cheques.** Para quitar contas com um cheque recebido, toque em **Pagar conta**, marque as contas de um único fornecedor e confira o total antes de **Confirmar repasse**. As que vencem primeiro recebem primeiro. A sobra vira crédito com o fornecedor. **Repassar** registra a entrega do cheque sem escolher contas. Também é possível **Depositar** ou registrar um cheque **Devolvido** pelo banco.
    **Desfazer** cancela um depósito ou repasse. Se o cheque pagou contas, elas reabrem e a sobra sai do crédito. Se já usou esse crédito, estorne primeiro o pagamento que o utilizou. No cheque
    devolvido, desfaz a devolução: o cheque volta a ficar depositado (ou em carteira), a saída da conta é estornada e a
    dívida lançada no Receber é cancelada. Desfazer a devolução é **sempre do gerente** e fica no histórico; se a
    dívida já recebeu algum pagamento, estorne o recebimento antes.
  - **Fluxo de caixa:** o que entrou e saiu, dia a dia, e os **próximos 30 dias** (crediário e cheques a receber, contas a pagar) começando do saldo das contas.
  - **Comissões.** Consulte e ajuste os percentuais em **Configurações › Comissão**. A taxa do item tem prioridade, mesmo se for zero. Sem taxa no item, vale a da pessoa. Em **Financeiro › Comissões**, feche os períodos em ordem, até ontem. Saldo positivo gera uma conta em **A pagar**. Saldo negativo passa para o próximo período. Se cancelar uma venda ou desfizer uma devolução após o fechamento, confira o acerto no período aberto.
- **Cheque na venda e no Receber:** forma **Cheque**, com número do 1º cheque, banco e "bom para". Botões **À vista, 30, 30/60, 30/60/90**: os cheques seguintes vêm um mês depois do outro, com o número em sequência.
- **Crediário:** botões **30, 30/60, 30/60/90** para as parcelas.
- **Caixa:** na sangria, escolha para onde vai o dinheiro (Caixa geral, banco ou nenhuma conta).
- **Início:** faixas também para **contas a pagar** de hoje e vencidas e para **cheques bons para depositar**.

### Novo na versão 0.4.1: busca e avisos

- **Busca com um campo só:** digite qualquer código (interno, de barras, original, de similar ou o código que o fornecedor usa), o nome (*óleo*) ou o modelo (*8PK1515*, junto ou separado). Quando acha por um código, aparece um **balão** ao lado do nome dizendo qual: *Cód. barras*, *Cód. original*, *Similar · Fram*, *Fornecedor · Dayco*. Achando pelo nome, não tem balão.
- **Avisos no Início:** faixa arredondada com o que vence hoje e o que está vencido no crediário. Clique para abrir o Receber; **arraste para o lado** para esconder até o dia seguinte. (Mudou na 0.9.20: veja **Avisos do Início**.)

### Novo na etapa 4 (parte A): crediário

- **Vender no crediário:** no Receber da venda, a forma **Crediário** (só com cliente cadastrado). Dá para dar uma entrada em dinheiro ou Pix e pôr o resto no crediário. Escolha em quantas **parcelas** (até 24) e, se quiser, o **1º vencimento**. Sem data: vence em 30 dias, ou no **dia do convênio** do cliente.
  - Se o cliente tiver parcela vencida, o Rustinho avisa. Para vender acima do limite de crédito, peça a senha de um gerente.
  - O comprovante sai com as parcelas e uma linha para o cliente **assinar**.
- **Receber** (no Início):
  - Em cima: total a receber, **vencido**, vence hoje e próximos 7 dias.
  - À esquerda: quem deve, com os atrasados primeiro. À direita: as parcelas do cliente.
  - Marque as parcelas ou receba tudo. Confira os juros e a multa. O desconto pode ser em reais ou em porcentagem. Se houver pagamento parcial, confira se o desconto vale para a parte quitada ou para o saldo. O pagamento abate primeiro a parcela mais antiga. Troco só em dinheiro.
  - **Recibo** em A4, **extrato** do cliente e **estorno** de pagamento (com motivo).
  - **Lançar dívida:** para quem já devia antes (caderninho ou outro sistema), em parcelas.
  - O que entra no crediário aparece no **Caixa** ("Recebido do crediário"), e o dinheiro conta na gaveta.
- **Cliente:** limite de crédito, **dia do convênio** (as parcelas vencem sempre nesse dia) e o botão **Ver o que deve**.
- **Configurações → Crediário:** % de **multa** por atraso e % de **juros ao mês** (padrão 0).
- Venda com parcela já paga não se cancela: estorne o pagamento antes.

## Organização do código

- `base/`: o que todo o resto usa, sem regra da loja: `erro.rs`, `numeros.rs` dinheiro e quantidades, `texto.rs` texto para busca, `documento.rs` CPF/CNPJ/placa, `gtin.rs` código de barras. Conferir com `cargo test -p rustinho-base`.
- `nucleo/`: regras da loja e banco de dados (SQLite), sem interface. Conferir com `cargo test -p rustinho-nucleo`.
  - `pessoas.rs` clientes e fornecedores, `compras/mod.rs` e `compras/nfe_xml.rs` compras pelo XML, `fiscal.rs` regras de ST e CSOSN.
  - `oficina.rs` ordens de serviço, `painel.rs` o Painel, `devolucoes.rs` trocas, devoluções e vale-troca, `etiquetas.rs` etiquetas e códigos de barras (EAN-13 e Code 128), `importar.rs` cadastros pelo XML.
  - `vendas.rs` vendas e orçamentos, `caixa.rs` abertura e fechamento, `impressao.rs` comprovantes em A4, `receber.rs` crediário e contas a receber, `pagar.rs` contas a pagar, `financeiro.rs` contas da loja e fluxo de caixa, `cheques.rs`, `comissoes.rs`, `avisos.rs` avisos do Início, `encomendas.rs` encomendas de clientes, `reposicao.rs` sugestão de compra, mais vendidos e parados, `troca/sync.rs` troca de dados entre os caixas.
- `app/cpp/pdf.cpp`: transforma o comprovante em PDF A4 (Qt).
- `nucleo/src/migracoes/` guarda as mudanças na estrutura dos dados. O Rustinho confere a versão da loja antes de iniciar uma atualização.
- `app/`: a janela. `src/` liga o Qt ao núcleo, `qml/` tem as telas e `base/Tema.qml` tem as cores, as fontes e as medidas.
- `app/fontes/`: as fontes do livro (Cormorant Garamond, Source Sans 3 e Source Serif 4) e as do cartão do código de recuperação (Edu NSW ACT Cursive no título, JetBrains Mono no código), com as licenças OFL em `LICENCAS/`. A Cormorant tem os acentos ajustados e números alinhados, como no livro (`preparar_fontes.py`).

## Próximas etapas

O que ainda falta ou não foi resolvido está em [PENDENCIAS.md](PENDENCIAS.md).

- Notas fiscais: NF-e e NFS-e
- Boletos e conciliação bancária
- Garantias e kits de serviço (ex.: revisão com as peças certas)
