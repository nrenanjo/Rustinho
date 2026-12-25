# Manual do Rustinho

O que cada parte faz, versão por versão. Para baixar e instalar, veja o [README](README.md).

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
- **Usuários:** cadastro, ativar e desativar, troca de senha. Todos têm acesso a tudo.
- **Configurações:** loja, CNPJ e estado da loja, nome do computador, nomes e lucro sugerido das tabelas de preço, troca da própria senha.
  - **Lucro sugerido:** cada tabela tem um para peças e outro para serviços. Ele vale para o que é novo e para o que já está cadastrado. Quem teve o preço mudado à mão fica como está.
  - **Confira os preços:** antes de mudar, o Rustinho mostra quantos preços mudam, quais são, quantos ficam como estão e por quê. Só muda depois que você confirma e um gerente digita a senha. Se algum preço mudar nesse meio-tempo, nada é gravado: a conferência é refeita, e o que você digitou continua na tela.
  - **Reaplicar uma tabela:** devolve ao lucro da tabela as peças que a acompanham e ficaram com outro lucro. Tem a mesma conferência e a mesma senha.

### Novo na etapa 2

- **Clientes e fornecedores:** um cadastro só (uma empresa pode ser as duas coisas). CPF e CNPJ conferidos, inclusive o CNPJ novo com letras. Busca por nome, CPF/CNPJ, telefone, cidade ou **placa do carro**. Carros do cliente, limite de crédito e histórico de alterações.
- **Compras pelo XML da NF-e:**
  1. Em Compras, **Importar XML** (F2) ou arraste os arquivos para a janela. Dá para escolher vários de uma vez.
  2. **Antes de gravar qualquer coisa**, o Rustinho confere a **assinatura digital do emitente** (veja "Compras pelo XML" abaixo). Nota adulterada, sem assinatura, de homologação ou com certificado fora da ICP-Brasil é recusada e **nada** é gravado.
  3. O fornecedor é cadastrado sozinho, com endereço, se ainda não existir.
  3. Cada item tenta se ligar sozinho a uma peça: pelo código que o fornecedor usou da última vez, pelo código de barras ou pelo código original/equivalente. O que não for achado fica em rosa: **Escolher peça**, **Cadastrar nova** ou **Não lançar**. A peça nova nasce com o custo da nota e o preço do lucro sugerido das tabelas, e continua acompanhando as tabelas. Sem lucro sugerido, ou num brinde sem custo, ela fica sem preço de revenda: a compra avisa, e o preço é digitado na hora da venda.
  4. Caixa com várias peças: diga quantas peças vêm em cada unidade da nota.
  5. **Frete pago à parte** (transportadora) é dividido entre as peças pelo valor de cada uma.
  6. O custo de cada peça já inclui frete, seguro, IPI e ICMS-ST, menos o desconto (o Simples Nacional não aproveita esses créditos).
  7. **Autorização da SEFAZ:** o XML não prova que a SEFAZ autorizou a nota. Até a consulta automática existir (PEND-15), o **gerente** confere a chave no portal da NF-e e usa **Registrar conferência…** na própria compra: escolhe o que o portal mostrou (Autorizada, Rejeitada, Cancelada ou Denegada), digita o **protocolo** de autorização (tem de ser o mesmo do XML), a data e hora da conferência e a **senha do gerente**. A compra mostra "Conferência humana do gerente … (não é prova automática da SEFAZ)" e tudo fica na auditoria. Rejeitada, cancelada ou denegada **nunca** pode ser lançada.
  8. **Lançar no estoque** (F2): só depois da conferência da autorização. Entra no estoque, o custo é atualizado e, se marcado, o preço de revenda segue o % de lucro de cada peça. A tabela que tem lucro e ainda não tem preço ganha o dela, mesmo quando o custo não mudou. Tudo fica no histórico da peça.
  8. A mesma nota não entra duas vezes. Uma compra lançada pode ser **estornada** (as peças saem do estoque).
- **Conferência fiscal** (hoje, Fiscal):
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
  - No carrinho dá para mudar a quantidade, o preço e o desconto (em R$ ou %). O desconto máximo de cada peça é respeitado.
  - Vender mais do que o sistema diz que tem **não trava**: aparece "só 2 no estoque" em rosa, e dá para **encomendar** (veja 0.4.3).
  - Cliente opcional: busque por nome, CPF, telefone ou **placa**, ou só digite um nome.
  - **Receber** (F2): dinheiro, Pix, débito, crédito ou outro, e dá para dividir entre várias formas. Clicar no nome da forma põe nela o que falta. O troco aparece grande. Crediário a partir da etapa 4 (veja abaixo).
  - Depois de receber: **Imprimir comprovante** (A4). O comprovante não é documento fiscal e diz isso.
- **Orçamentos:** no Vender, **Salvar como orçamento** (F6), com validade e observações. Sai impresso em A4. Na lista de orçamentos, **Vender** põe tudo no carrinho de novo. Orçamento vencido também vira venda **pelos preços do orçamento** (0.9.19), **só para o cliente do orçamento e até a quantidade orçada**; a mais vai em outra linha, pelo preço de hoje. Abaixo do preço do orçamento, vale o desconto máximo de sempre.
- **Caixa:** abertura com o troco da gaveta, **sangria** e **suprimento**, "dinheiro na gaveta" sempre à vista, vendas por forma de pagamento e **fechamento** com o dinheiro contado (mostra se sobrou ou faltou e imprime). Cada venda pode ser aberta, reimpressa ou **cancelada** (as peças voltam ao estoque).
- **Compras:** quando o custo de uma peça **baixa**, a compra pergunta se o preço de revenda fica ou baixa junto. Se a peça ainda não tem preço, pergunta se ela continua assim ou ganha o preço do lucro dela; se ganhar, a venda passa a usar esse preço. Quando o custo sobe, o preço segue o % de lucro. Com “Atualizar o preço de revenda” desmarcado, a compra não mexe nos preços e não pergunta.
- **Vários caixas juntos (Wi-Fi):**
  1. No computador novo, na primeira vez que o Rustinho abrir: **"Já uso o Rustinho em outro caixa da loja: juntar este computador"**. Ele mostra o **código deste computador**.
  2. Num caixa da loja com a **troca de dados ligada** (sem ela o convite não sai), o gerente abre **Configurações → Caixas da loja → Aprovar caixa novo**, digita esse código e um nome para o computador novo (Caixa 2, 3, 4) e confirma com a senha dele. Sai o **convite** (QR ou código).
  3. No computador novo, use o convite. Em segundos chegam usuários, peças, clientes, estoque e vendas.
  4. Daí em diante, cada venda, compra ou cadastro aparece nos outros caixas em poucos segundos. Sem internet ou sem rede, cada caixa continua vendendo e acerta quando a rede volta.
  - Sem outro computador da loja funcionando para gerar o convite, o gerente pode **aprovar este mesmo computador**, com a senha dele, em Configurações → Caixas da loja.
  - Os caixas se acham sozinhos. Se a rede não deixar, digite o endereço do outro caixa (aparece em Configurações).
  - Tudo vai criptografado com as chaves da loja. Portas usadas: TCP 47810 e UDP 47811 (libere no firewall, se houver).
  - Se o mesmo cadastro for mudado em dois caixas ao mesmo tempo, fica a mudança mais recente. O estoque nunca se perde, porque é a soma das entradas e saídas de todos os caixas.
- **Impressão A4:** o Rustinho cria um PDF e abre no visualizador de PDF, de onde se imprime com Ctrl+P. Em Configurações dá para mandar **direto para a impressora padrão**. Endereço e telefone da loja (em Configurações) saem no comprovante e no orçamento.

## Atalhos

| Tecla | O que faz |
|---|---|
| F11 | Buscar peça (de qualquer tela; do Início, com o que estiver na busca) |
| F2 | Nova peça (na lista) / Salvar (no cadastro, usuários e configurações) |
| Enter | Abrir a peça escolhida / confirmar |
| ↑ ↓ | Andar na lista de peças enquanto digita a busca |
| Esc | Voltar (pergunta antes se houver alteração não salva) |
| F2 em Compras | Importar XML |
| F2 numa compra | Lançar no estoque |
| Enter | Também aperta o botão que está em foco |
| F2 no Vender | Receber |
| F6 no Vender | Salvar como orçamento |
| Esc no Vender | Limpa a busca; de novo, pergunta se limpa a venda |
| F12 | Mostrar ou esconder CPF/CNPJ, custo, lucro e saldos |
| F2 nas Etiquetas | Imprimir |
| F2 na Oficina | Nova OS (dentro da OS: salvar) |

## Onde ficam os dados

| Sistema | Banco de dados | Backups |
|---|---|---|
| Windows | `%LOCALAPPDATA%\Rustinho\rustinho.db` | `%LOCALAPPDATA%\Rustinho\backups` |
| Linux | `~/.local/share/rustinho/rustinho.db` | `~/.local/share/rustinho/backups` |
| Android (fora desta versão) | dentro do app (só ele vê) | dentro do app |
| Portátil (ZIP de teste) | `dados\rustinho.db`, na pasta do `rustinho.exe` | `dados\backups` (só dentro da pasta) |

Para começar do zero, feche o Rustinho e apague essa pasta (os backups vão junto: copie antes se quiser guardar). No Windows, o desinstalador oferece apagar os dados.

### Novo na versão 0.9.20

- **Início:** ícones novos: Compras (sacola), Oficina, antes Ordens de serviço (carro), e Painel (velocímetro). O nome de quem entrou aparece inteiro também na Cerejeira: quando é comprido, o ramo de flores dá lugar a ele.
- **Botões e pílulas:** os botões têm a forma de pílula. As pílulas de escolha funcionam pelo teclado: **Tab** chega na escolhida, as **setas** andam, **Início** e **Fim** vão às pontas, e **Enter** ou **Espaço** escolhe. Andar por elas não troca a escolha, nem o valor, nem o vencimento. Nos prazos do crediário, um número digitado ali vai para **Parcelas**; nos dos cheques, para o **Nº do 1º cheque**, quando ele ainda está vazio (um número já escrito não ganha um algarismo a mais). Nas outras pílulas, digitar um número não muda nada.
- **Cód.não-GTIN:** o selo da peça não é mais verde: tem a cor clara dos outros selos.
- **Janela estreita ou baixa:** no Estoque, o alto da tela sobe junto com a lista, e a lista ganha a altura toda. Quando não há nada para mostrar, a explicação aparece inteira.
- **Configurações:** se uma parte não pôde ser salva, as outras são salvas, e o Rustinho diz o que ficou sem salvar.
- **Painel:** a pílula acesa é sempre a do período dos números que estão na tela. **Escolher datas** abre as datas e só acende quando os números das datas escolhidas aparecem; tocada de novo, fecha as datas sem apagar o que foi escrito.
- **Importar cadastros por XML** (antes, "Trazer cadastros pelo XML"; o botão **Importar XML** em Peças, Clientes e Fornecedores): três passos, um por vez: **escolher** os arquivos, **ler** e a **prévia**.
  - **Lendo:** mostra quantos arquivos já foram lidos. O Rustinho continua respondendo: a seta e o **Esc** voltam à escolha na hora, e nada foi gravado.
  - **Prévia:** um quadro com o que cada cadastro traz de novo e o que já existe. Toque numa linha (ou **Espaço**) para deixá-la **de fora**: ela fica de fora também se a prévia for refeita. Nas peças já cadastradas só entram o código de barras (GTIN) e o código do fornecedor, e a linha diz quantas são e o nome das primeiras (até seis). Só o **Cadastrar** grava.
  - **Pendências de identificação:** a outra aba da mesma janelinha, com o número das que esperam por você. São os itens das notas que o Rustinho não reconheceu. Depois de cadastrar, se sobrou algum, ela abre sozinha. Toque num item e escolha:
    - **Associar** a uma das peças parecidas, ou a outra que você procura em **Escolher peça existente**;
    - **Usar dados do XML** para cadastrar uma peça nova, já com o nome, o código, a unidade e o código de barras da nota. Se o código que você escreveu já é de outra peça, o próprio campo diz de qual, e nada é gravado. O código de barras que você apagou não volta, e um código da nota que já é de outra peça não entra na nova;
    - **Descartar**, com o motivo e a senha do gerente (quem já entrou como gerente não digita a senha). O item continua na nota de compra.
  - As mesmas pendências estão no assistente (**Abrir assistente**), e o que foi feito na aba também se desfaz lá, em **Ver o que foi feito**. As que só o gerente resolve ficam em **Diferenças entre caixas**: o pé da lista diz quantas são.
  - **Nada se perde:** os arquivos escolhidos, o que ficou de fora e o que você escreveu nas pendências vão sozinhos para os **Rascunhos**. No **Continuar**, o Rustinho volta à mesma aba, pede a senha do gerente outra vez, diz o nome dos arquivos que não estão mais no lugar e lê os outros de novo. Se um item em que você escreveu passar a esperar o gerente, o que você escreveu continua guardado, caso ele volte; se outro caixa já o resolveu, a lista diz isso quando você voltar a ela.
- **Olho:** também funciona pelo teclado (**Tab** até ele e **Espaço** ou **Enter**), além do **F12**. Na Cerejeira, usa as cores do tema.
- **"Guardado às" e "Não salvo":** ficam sempre no alto, à direita. Quando falta espaço, são os botões que descem.
- **Receber:** a conta do cliente abre e rola do mesmo jeito com poucas ou com muitas parcelas, e o número da parcela (**2/14**) aparece sempre inteiro. Receber uma parcela, mostrar as pagas ou mudar o tamanho da janela não tira você do lugar da lista.
- **Listas em dia:** Encomendas, Mais vendidos, A pagar, Cheques e o Histórico (em **Configurações**) se atualizam sozinhos, em menos de meio minuto, quando algo muda em outro caixa. Nas quatro primeiras, você continua no mesmo lugar da lista. Com uma janelinha aberta, a lista espera você terminar. Se a senha do gerente foi digitada só para ver A pagar, Cheques ou o Histórico, essas listas não se atualizam sozinhas: elas se atualizam quando você mexe nelas, e a liberação do gerente acaba no prazo de sempre, mesmo com a tela parada. A lista do Google Drive se atualiza depois de um backup; quando você sai dessa parte e volta, aparecem os backups deste computador, e tocar em **No Google Drive** busca os de lá de novo.

### Novo na versão 0.9.19

- **Backup nesta Beta:** o Google Drive fica desligado e volta na versão 0.9.20. As cópias ficam neste computador e no pen drive. Num computador novo (ou reinstalado), a primeira tela oferece "Restaurar de um pen drive ou outra pasta".
- **Contas de gerente e código de recuperação:**
  - A loja não depende mais de um computador principal. Não existe mais "senha da rede". Um computador novo entra pelo **convite**, que um gerente gera num caixa com a **troca de dados ligada**.
  - Cada gerente tem a própria conta e a própria senha (no mínimo 4 caracteres). Quem cria a loja recebe um **código de recuperação** pessoal: anote e guarde bem.
  - Nesta Beta, o código de recuperação serve só para **restaurar uma cópia de segurança** (a cópia abre com a senha de um gerente ou com esse código). Ele não troca senha e ainda não pode ser trocado por um novo.
  - **Senha de gerente esquecida não se recupera nesta Beta**: ninguém consegue trocá-la. Por isso todo gerente, inclusive quem criou a loja, precisa guardar bem a própria senha.
  - Cada conta de gerente tem **20 mudanças** para toda a vida dela: trocar a própria senha ou criar outro gerente gasta uma, e as telas mostram quantas restam. Quando acabam, a conta continua entrando normalmente, mas não troca mais a senha nem cria gerentes nesta Beta.
- **Regras do dia a dia (decisões do dono, 24 e 25/11/2026):**
  - **Olho de Hórus:** com o olho fechado, somem o custo, o % de lucro (com os títulos deles), os valores das telas de
    resultados e os saldos e totais do Caixa. O preço de venda continua à vista e, na ficha da peça, sobe para o lugar
    do custo. O olho só muda o que aparece na tela e nunca atrapalha o fechamento do caixa.
  - **Sair:** o "Trocar usuário" saiu do Início. Para outra pessoa assumir o caixa, use **Sair** na tela de
    **Usuários**: o Rustinho continua aberto e cada venda fica no nome de quem fez. Quem não é gerente abre a tela de
    Usuários sem senha, mas vê só o **Sair**; criar, mudar senha ou desativar usuários continua pedindo a senha do
    gerente (**Mexer nos usuários**).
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
  - **Custo só para quem vê os resultados:** também na lista do que comprar (na tela e impressa) e em "Comprado por
    fornecedor".
  - **Crediário:** se o cliente paga uma parcela atrasada em duas vezes, a multa e os juros não são cobrados de novo
    no segundo pagamento. Daí em diante, só os juros dos dias seguintes, sobre o que falta.
  - **Desconto da venda:** o desconto dado na venda inteira respeita o desconto máximo de cada peça.
  - **Bonificação:** uma compra com custo zero não muda o custo da peça.
  - **Comissão:** fecha só até ontem. As vendas de hoje ainda podem entrar; na tela, **Ver até ontem** mostra o
    período que dá para fechar. A devolução feita depois de fechada a comissão desconta no período em que foi feita,
    e o período fechado não muda.
  - **Venda cancelada depois do fechamento do caixa:** continua no dia em que foi feita, e o fluxo de caixa mostra o
    cancelamento à parte, no dia dele.
  - **Pendências do XML:** dá para descartar uma pendência, com o motivo, que fica no histórico. Descartar um
    rascunho de compra fecha as pendências dele.
  - **Trazer cadastros pelo XML:** a prévia só precisa ser refeita se mudarem peças, pessoas ou códigos. Uma venda no
    meio do caminho não atrapalha mais.
  - **Histórico do cadastro:** quando o telefone, o celular, o e-mail ou o endereço (CEP, rua, número, complemento,
    bairro) mudam, o histórico guarda só que mudou ("Telefone alterado", "E-mail alterado"...), sem o dado antigo nem
    o novo. A cidade e a UF continuam com o antes e o depois. O que já estava no histórico fica como estava.
  - **Segunda via do recibo do crediário:** sai com o cadastro **de hoje** do cliente. Se o endereço ou o nome mudaram
    depois do pagamento, a segunda via mostra o novo.

- **O trabalho em andamento não se perde:**
  - Enquanto você preenche uma ficha de peça, um cadastro de cliente ou fornecedor, uma venda no carrinho, um recebimento de crediário, uma ordem de serviço ou a conferência de uma compra, o Rustinho guarda sozinho o rascunho neste computador (senhas nunca são guardadas). Aparece **Guardado às HH:MM** quando está mesmo guardado.
  - Se o trabalho for interrompido (troca de usuário, fechar a janela, falta de luz ou travamento), ao entrar de novo o Início mostra **Continuar de onde parou?**. O trabalho volta sempre como **rascunho** para você conferir: nenhuma venda, pagamento, estoque ou cadastro é concluído sozinho. Se a operação já tinha terminado antes da queda, o Rustinho mostra o resultado, sem repetir.
  - Se o cadastro que você estava mudando foi mudado por outro computador nesse meio-tempo, o Rustinho mostra a diferença antes de salvar.
  - **Cada um vê os seus rascunhos.** O gerente só vê que existem rascunhos de outras pessoas, sem abrir. Se a pessoa foi **desativada**, o gerente pode abrir, concluir ou descartar o rascunho que ela deixou, com a senha do gerente, e isso fica no histórico.
  - **Rascunhos antigos e backup:** um rascunho parado há mais de 30 dias aparece como **abandonado**, mas nunca é apagado sozinho. O backup leva os rascunhos junto. Ao restaurar o backup em outro computador, os rascunhos aparecem no Início como **do computador anterior**; quem fez o rascunho pode descartá-lo ali.
  - **Fechar no meio de uma operação:** se você fechar a janela enquanto o Rustinho lê arquivos, faz um backup ou confere uma senha, ele diz o que está fazendo e deixa você esperar ou sair. Se houver mudança ainda não salva nas Configurações, ele pergunta antes de sair.
- **Dois Rustinhos no mesmo computador:** o Rustinho só ocupa as portas da troca de dados quando a troca de dados está ligada, e as libera ao desligar. Uma cópia de teste ou de treino em outra pasta (ou o portátil junto do instalado) não atrapalha a loja. Se os dois estiverem com a troca de dados ligada, o segundo continua funcionando normalmente, mostra qual loja e qual caixa está usando a porta e oferece **Tentar de novo** (no Início e em **Configurações › Simultaneidade › Caixas**) para voltar a trocar dados quando o outro fechar, sem reiniciar.
- **Colar e Copiar nos campos:** a lupa saiu das barras de pesquisa. As barras de pesquisa e os campos de texto têm **Colar** e **Copiar**. Em senhas não dá para copiar nem colar; dá para colar só o **convite** e o **código do caixa novo**. Se não houver nada copiado, o Rustinho avisa e o campo fica como estava.
- **Notificações com padrão visual fixo:** todos os cartões de notificação (expandidos e minimizados) mantêm identidade visual própria em degradê rosa e pêssego nos três temas (Claro, Escuro e Planeta Roxo), enquanto os avisos rápidos preservam o verde/vermelho semântico.
- **Compras e importação compartilhada de XML:** em **Compras**, além de selecionar vários arquivos ou arrastá-los para a tela, o botão **Escolher uma pasta** importa pastas inteiras com subpastas; notas de outro CNPJ são deduplicadas por nota com orientação clara; **Pronta para lançar** ganha destaque visual próprio; e em **Peças › Trazer cadastros pelo XML**, a opção **Notas de compra em Compras** leva automaticamente as notas válidas de fornecedores em rascunho para Compras numa única importação, criando peças inequívocas automaticamente e enviando itens duvidosos para conferência sem perda de dados.

### Novo na versão 0.9.18

- **Lista de peças (0.9.18-dev.3.2):** a listagem de peças recupera o desenho visual e a densidade da dev.2 (uma linha de ~64 px por item, cerca de 10 peças por tela de 1080 px). A primeira coluna passa a exibir exclusivamente o **código do fornecedor** em 84 px (com um traço `—` quando não houver código de fornecedor, sem empilhar códigos ou nomes). A descrição completa do produto permanece na coluna central com destaque absoluto e largura protegida contra colapso. Quando a busca encontra a peça por código de fornecedor, o balão ao lado do nome apresenta a identificação formatada `Fornecedor · CÓDIGO · NOME DO FORNECEDOR` (com largura máxima de 360 px no computador). Paginação determinística de 50 em 50 itens baseada estritamente nos resultados filtrados, com navegação fluida por PageDown (avança para a próxima página) e PageUp (recua para a anterior), e contagem de pendências de XML recalculada somente ao entrar na tela ou após importações.
- **Fiscal → Loja na mesma tela:** quando Configurações › Fiscal precisa do estado e do CNPJ da loja, o Rustinho leva à aba **Loja** sem abrir outra tela por cima. Desistir (Esc) volta ao Fiscal; uma regra de ST ainda não salva continua lá. Salvar só o estado volta ao Fiscal dizendo o que ainda falta.
- **Linux (AppImage): janelas de arquivo e de pasta do sistema.** "Importar XML", "Escolher uma pasta" e as outras janelas de escolher arquivo passam a ser as do KDE, do GNOME ou da área de trabalho em uso (pelo portal do sistema, o xdg-desktop-portal). Num Linux sem portal, aparece a janela do próprio Rustinho, como antes. Para ficar sempre com a do Rustinho, abra assim: `QT_QPA_PLATFORMTHEME= ./Rustinho-0.9.18-Linux-x86_64.AppImage`.
- **Aviso de caixa sem contato:** com a troca de dados ligada, um caixa da loja que não troca dados com este há **24 horas** ou mais aparece no Início como **Atenção**, com a hora da última troca e o que fazer (ver se ele está ligado e na mesma rede, ou retirá-lo da loja). O aviso some sozinho na primeira troca que der certo.
- **Android 12 ou mais novo:** os dados do Rustinho não entram no backup do Google nem na transferência de um celular para outro. O backup da loja é o do próprio Rustinho (Configurações › Backup).
- **Operações demoradas:** a trava contra o clique duplo sempre se solta no fim, mesmo quando a operação para com um erro inesperado.
- **Notificações:** o botão das notificações de diferenças entre caixas e de códigos repetidos agora diz **Ver duplicatas** (antes, "Resolver no Gerente"), que é para onde ele leva (Configurações › Simultaneidade › Duplicatas).
- **Senha do gerente pedida por uma notificação:** se quem está usando é caixa, abre uma notificação que leva a uma parte do gerente e desiste da senha (Voltar ou Esc), o Rustinho volta para a tela de antes, em vez de deixar a pessoa em Configurações › Loja.
- **Navegação guiada e sessão encerrada:** se a sessão acaba no meio de uma navegação guiada (usuário desativado em outro caixa, backup restaurado), a faixa de orientação e o escurecimento somem antes de a tela de entrada aparecer.
- **Backup no Google Drive:** cada computador só apaga no Drive as cópias antigas que ele mesmo mandou. Antes, um computador apagava cópias de outros que tinham o mesmo nome de caixa na mesma conta do Google (outra loja, um Rustinho portátil de teste) ou guardava menos dias que eles. As cópias que já estavam no Drive antes desta versão não são apagadas por ninguém: apague à mão, na pasta "Rustinho Backup", as que não quiser.
- **Backup no Google Drive, conferido:** a cópia mandada ao Drive só conta como guardada depois de o Rustinho conferir que a de lá é igual à daqui (tamanho e resumo do conteúdo, calculado pelo próprio Drive). Se não conferir, aparece "A cópia no Google Drive não confere com a deste computador", a hora do último envio não muda e as cópias antigas lá não são apagadas; o Rustinho manda de novo no próximo envio. Uma cópia que ficou pela metade no Drive (envio cortado) também é mandada de novo.
- **Restaurar um backup:** ao restaurar do Google Drive, a troca de dados com os outros caixas só para depois de o arquivo ser baixado e conferido (antes, ficava parada durante todo o download). Se o computador desligar no meio, ao abrir o Rustinho termina a restauração só se o banco já tinha sido trocado; se não tinha, nada muda. Se algo der errado depois de trocar o banco (disco cheio, por exemplo), aparece "O backup foi copiado, mas a restauração não terminou. Feche e abra o Rustinho": até fechar e abrir, nada é gravado, a troca de dados fica parada e o backup automático não copia esse banco. O registro "restaurou um backup" na auditoria é gravado junto com o fim da restauração, também quando ela termina ao abrir.
- **Sessão encerrada com uma janelinha aberta:** se a sessão acaba (usuário desativado em outro caixa, backup restaurado) com uma pergunta ou o pedido da senha do gerente na tela, a janelinha fecha junto, sem confirmar nada, e a senha da próxima pessoa vai para o campo certo da tela de entrada.
- **Importar várias notas de compra:** a mensagem final não diz mais que a assinatura digital não é conferida: ela é conferida em toda nota importada (nota sem assinatura válida é recusada).
- **Busca de peças:** as palavras podem vir em qualquer ordem e cada uma pode estar num lugar diferente da peça (por exemplo, "terminal tcf" acha a peça pelo nome e pelo código do fornecedor). O código do fornecedor e o código antigo também são achados pelo começo ("TCF" acha "TCF-01") e com as partes em outra ordem ("01 TCF"). "rg08", "rg-08" e "rg 08" dão o mesmo resultado. Uma palavra de 1 ou 2 letras ou números só é procurada no começo das palavras ("rg" não acha mais "cargo"); com 3 ou mais, também no meio, mas depois das que começam por ela. "1.6" acha "1.6", não "16V". Quando a peça foi achada por um código de fora, o balão diz de onde ele veio (fornecedor ou código antigo). A busca ficou mais rápida em lojas com muitas peças.
- **Temas:** a aparência se escolhe em **Configurações › Aparência**: Dely, Dely noite, Cerejeira e Cerejeira noite (o seletor que esta versão tinha no Início saiu na 0.9.20). No Dely, o botão principal, a linha escolhida e o campo com o cursor ficam em magenta; na Cerejeira, na cor de cereja. Muda na hora e fica gravado neste computador (cada caixa escolhe o seu). Quem usava o fundo cinza ou o preto continua no claro ou no escuro.
- **Campos:** o campo mostra o que está acontecendo: contorno fino quando vazio, mais forte quando preenchido, **magenta com brilho** com o cursor, **vermelho com brilho** com erro (a mensagem fica embaixo), apagado quando não pode mudar e **verde com ✓** quando o número confere (CNPJ da loja, CPF/CNPJ de clientes e fornecedores e código de barras da peça). O verde é só um aviso: ao salvar, o Rustinho confere de novo.
- **Código de barras que não é GTIN** (com letras, de tamanho diferente ou com o último dígito que não confere): é aceito e guardado como foi digitado, e a peça ganha o selo **Cód.não-GTIN** ao lado do campo e do nome na lista. O leitor e a busca acham a peça por ele.
- **Unidades de medida em ordem:** na escolha da unidade da peça, a 1ª linha tem as 5 unidades com mais peças ativas; a 2ª, as 5 seguintes, e as que mais venderam nas últimas 24 horas entram pela direita (até 5, a que mais vendeu primeiro); depois vêm todas as outras em ordem alfabética. Cancelamentos e devoluções de vendas dessas 24 horas descontam. No celular, 3 por linha. Criar uma unidade com sigla que já existe ("kg", "KG" ou " KG ") é recusado: "Já existe uma unidade com a sigla 'KG'. Escolha outra sigla."
- **Estoque inteiro:** peça em unidade que não vende quebrado (UN, PC, PAR...) também não aceita vírgula no estoque: no ajuste, no estoque inicial e no estoque mínimo ("UN é contado inteiro (sem vírgula).").
- **Produto ou serviço:** ao trocar o tipo na ficha, o fiscal do outro tipo (NCM, CEST, IPI, combustível de um produto; ISS de um serviço) não vai junto ao salvar. O que foi digitado continua na tela: voltar o tipo antes de salvar devolve tudo.
- **Listas em faixas:** todas as listas de registros (peças, clientes, vendas, contas, parcelas e as outras) alternam a cor das linhas, para não perder a linha na leitura.
- **Seta de retorno e Esc:** no computador, a seta (só o desenho, num vidro roxo) fica no mesmo lugar em todas as telas (no alto, à esquerda, a cerca de 1 cm da borda), e o **Esc faz o mesmo que a seta**; com texto numa busca, o Esc também volta direto. **No celular (Android), não há a seta:** o **botão Voltar e o gesto de voltar** do aparelho fazem o mesmo, e o título sobe para o lugar dela. Na ficha da peça e na do cliente/fornecedor, o "Cancelar" do alto saiu: a seta (ou o Voltar do celular) pergunta "Descartar alterações?" quando há algo não salvo.
- **Janelinhas:** no computador, fecham pela seta no canto (ou pelo Esc); no celular, pelo botão Voltar ou pelo gesto do aparelho (sem a seta). Saíram os botões "Fechar"/"Cancelar" que só fechavam; ficam os que fazem alguma coisa (salvar, confirmar, descartar). No Planeta Roxo, as janelinhas de sangria, fechar o caixa, receber, estornar e cancelar venda passam a ter os textos legíveis.
- **Clique enquanto a tela se move:** quando um aviso (ou a orientação da navegação guiada) aparece ou some, a tela desce ou volta. Um clique dado nesse instante é ignorado, para não cair na linha errada. Basta clicar de novo. No celular, um arrasto (rolar com o dedo) que começa nesse instante também é ignorado; basta arrastar de novo.
- **Clique logo depois de a lista mudar:** quando uma ação numa linha faz a lista mudar debaixo do ponteiro (por exemplo, "Já pedi" tira a encomenda da lista e a de baixo sobe para o lugar dela), os botões ignoram o clique por 0,4 s, para o 2º clique não marcar a encomenda de baixo. Se a lista não muda, nada é ignorado; a rolagem com o dedo continua normal.
- **"Marcar todas como pedidas"** (Estoque › O que comprar) pergunta antes ("Marcar as N encomendas como pedidas?") e só marca com a confirmação.
- **Início:** dentro da busca, **colar** (à esquerda) e **copiar** (à direita). Ícones novos: Peças (chave inglesa) e Ordens de serviço (prancheta).
- **Etiquetas de peça com código repetido:** a peça que não pode sair agora (o código dela é igual ao de outra) fica na lista **"Não saem agora"**, com o motivo e as opções **Ver duplicatas**, **Abrir a peça** e **Tirar**. Ao voltar de lá, o Rustinho confere de novo e, se já estiver resolvido, a peça volta para a lista das que saem.
- **Transferência entre contas sem conta de destino:** a janela da transferência tem **Cadastrar conta**. Ao salvar a conta nova, a transferência volta com ela escolhida e com o que já estava digitado; nada é transferido sem o clique.
- **Nova OS que não pode virar rascunho** (um caixa da loja impede, pela troca de dados): ao sair da OS, a janela mostra o motivo e as opções **Ver caixas** (leva a Configurações › Simultaneidade › Caixas, pede a senha do gerente uma vez e destaca o caixa que impede) e **Sair sem salvar**; a seta volta para a OS, que pode ser salva normalmente. Resolvido em Caixas, a janela de saída abre de novo e o rascunho só é salvo com o clique em "Salvar rascunho".
- **Modo seguro:** a faixa vermelha tem o botão **Restaurar um backup** (quando há alguém dentro). Ele leva a Configurações › Backup, que pede a senha do gerente antes de abrir.
- **Celular, toque com o dedo:** botões, campos, caixas de marcar, pílulas e o olho da senha respondem ao toque numa área de pelo menos 48 dp (o tamanho recomendado para o dedo), mesmo os que parecem menores. O desenho é o de sempre; mudam só o seletor de tema (um pouco mais comprido) e as linhas do Fiscal e da DRE (mais altas). No computador nada muda.
- **Celular, compra:** na linha do item ainda sem peça, os botões (Escolher peça, Cadastrar nova, Não lançar) ficam numa linha própria, embaixo do texto, em vez de por cima dele; a lista da compra abre do começo, com os avisos do topo à vista.

### Novo na versão 0.9.15 (correções da auditoria)

- **Duas lojas não se misturam mais pela rede:** cada loja tem agora uma identidade própria, criada quando a loja é configurada. Um computador que foi configurado como **outra loja** (mesmo com a mesma senha da rede) não troca dados com esta: os dois recusam e aparece o aviso crítico **"Troca de dados recusada"**, dizendo que nada foi misturado. Para ser caixa desta loja, o computador precisa entrar pela opção **"Entrar numa loja que já existe"**, com o banco vazio; se é de outra loja, troque a senha da rede de uma das duas. Lojas que já trocavam dados antes da 0.9.15 continuam se reconhecendo (cópia e restauração de backup também). *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Juntar um caixa novo:** enquanto o caixa novo está recebendo a loja, ele abre direto na tela de juntar (não dá para configurar outra loja no meio). A loja de que ele recebe primeiro fica **escolhida**: até terminar de entrar, nenhuma outra loja com a mesma senha da rede consegue mandar dados para ele. **Voltar** desfaz a tentativa inteira: desliga a troca de dados, apaga a senha e os endereços da rede e **apaga o que já tinha chegado da outra loja**, deixando o banco como novo — sem tocar nas preferências deste computador nem nos backups. Sem tentativa nenhuma, Voltar não mexe em nada. Se algum dado que veio da outra loja também foi mexido neste computador (não dá para saber de quem é), nada é apagado e o Rustinho pede para chamar o suporte. *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Ligar a troca de dados ou mudar a senha da rede** pede o gerente, sempre (inclusive no primeiro caixa), com a troca de dados ligada ou desligada. A senha da rede nova precisa ter pelo menos 4 caracteres, também com a troca desligada; e para ligar a troca a senha gravada também precisa ter. Mudar só os endereços continua em Configurações. *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Venda, recebimento, pagamento e os outros lançamentos não se repetem:** se a rede ou o computador engasgar e o mesmo pedido chegar duas vezes, ele é gravado uma vez só. Duas vendas iguais feitas de propósito (o mesmo cliente comprando a mesma peça duas vezes seguidas) continuam sendo duas vendas.
- **Troca de dados que para sozinha:** se uma parte da troca com os outros caixas cair por um erro interno — ou nem conseguir começar, por exemplo porque outro programa está usando a porta da troca de dados —, o Rustinho tenta de novo sozinho, algumas vezes, com uma espera maior a cada vez. Enquanto isso o Início mostra **"A troca de dados não está funcionando"** com o motivo; se voltar, o aviso vira "Troca de dados · teve um problema e voltou sozinha". Se falhar 5 vezes em 10 minutos, ela para de vez e aparece o aviso crítico **"A troca de dados parou"**, com o motivo (as vendas continuam; se for porta ocupada, feche o outro programa; depois feche e abra o Rustinho; se continuar, chame o suporte). Em Configurações › Caixas da loja aparece a mesma coisa, em vez de parecer que a troca está funcionando. Com a troca de dados desligada, uma porta ocupada não vira alarme no Início.
- **Banco com defeito — modo seguro:** ao abrir, o Rustinho confere o banco de dados antes de gravar qualquer coisa. Se achar defeito (ou não conseguir conferir), ele abre em **modo seguro**: uma faixa vermelha fica em todas as telas e nada é gravado — vendas, recebimentos, estoque, caixa, cadastros, compras e a troca de dados com os outros caixas ficam parados; dá para consultar e para entrar. **Não continue a operar nesse computador.** O arquivo do banco fica como está e os backups bons não são apagados. Para sair: restaure um backup bom em Configurações › Backup (com a senha do gerente) e depois **feche e abra o Rustinho** (o banco restaurado é conferido de novo), ou chame o suporte. Uma cópia feita do banco com defeito é só para o suporte: o nome dela começa com `rustinho-defeito-`, ela pode estar incompleta, não aparece para restaurar e nunca entra no lugar de um backup bom. O backup automático e o de fechar não rodam no modo seguro. Um banco de **versão anterior** com defeito também é conferido **antes** da atualização: ele não é atualizado nem copiado e abre em modo seguro como está (o Início e Configurações › Backup funcionam, para restaurar).
- **Atualização da versão:** a cópia de segurança feita antes de atualizar o banco **nunca é apagada**. Se o banco já tem uma cópia igual, ela é reaproveitada (não enche o disco de cópias repetidas). Se a cópia de antes não puder ser feita (disco cheio, por exemplo), o banco não é mexido e aparece o motivo; ao abrir de novo, o Rustinho tenta outra vez.
- **Simultaneidade (Configurações › Backup › Simultaneidade):** Duplicatas, Códigos, Pendências e Histórico pedem a senha do gerente **uma vez**, para a área inteira. Essa senha **não abre** a pílula Gerente, que continua pedindo a sua. Os avisos de duplicatas e de códigos levam para "Simultaneidade › Duplicatas".
- **Olho em Receber:** com o Olho fechado, a tela Receber não mostra nenhum valor em reais (totais, clientes, parcelas, recibo). O botão do Olho e o **F12** abrem e fecham sem sair da tela. A cobrança funciona igual com o Olho fechado. De propósito (decisão do dono): o campo onde se digita o valor a receber continua legível (mostra o que se digita, sem mostrar os outros valores); e com uma janela aberta por cima (a de receber, o recibo) nem o F12 nem o botão do Olho mudam nada — o Olho fica como estava.
- **Ordem de serviço:** o número da OS é **de cada caixa** (o Caixa 1 e o Caixa 2 podem ter cada um uma OS nº 1). Por isso a lista, a ficha, os avisos, o histórico do carro e a entrega na venda mostram também o caixa ("OS 1 · Caixa 2").
- **Encomendas:** como a OS, o número da encomenda pode repetir entre caixas que ficaram sem rede (o Caixa 1 e o Caixa 2 podem ter cada um uma encomenda nº 1). Por isso a tela de encomendas, a de comprar, a venda e a lista de compra impressa mostram também o caixa ("Encomenda nº 1 (Caixa 2)").
- **Parcela paga duas vezes, vale usado duas vezes:** se dois caixas sem rede receberem a mesma parcela, pagarem a mesma conta ou usarem o mesmo vale-troca, depois da troca de dados o Rustinho **não apaga nada**: mostra a diferença em **Simultaneidade › Duplicatas** (o Início avisa), dizendo quem, quanto, quais operações e em que caixa. O gerente corrige pelo caminho de sempre (estornar o recebimento ou o pagamento que sobrou, ou cancelar pela venda) e a diferença sai sozinha; ou toca em **Entendi** para deixar como está (por exemplo, se devolveu o dinheiro por fora). Isso fica no histórico.
- **Compras:** descartar um rascunho de compra fica no histórico (quem descartou e quando). Lançar uma compra marcando "os preços seguem o % de lucro" muda o preço de venda das peças já cadastradas: isso pede a senha do gerente (como mudar o preço no cadastro). Sem mudar preço, o caixa lança a compra sozinho, como sempre.
- **Fiscal:** "Ver opções de integração" só avisa que a integração ainda está em planejamento; **nenhuma nota é emitida** (veja `docs/INTEGRACOES_EXTERNAS.md`).

### Novo na versão 0.9.14

- **Caixa já fechado não muda mais:** cancelar uma venda, estornar um recebimento ou desfazer uma devolução de um caixa que **já foi fechado** não mexe no fechamento daquele dia (ele continua como foi impresso). O dinheiro que sai (cancelamento, estorno) ou volta (devolução desfeita) fica **na gaveta aberta deste computador**, como sangria ou suprimento com o nome da operação ("Cancelamento da venda 12 · Caixa 1 (caixa já fechado)"). Sem caixa aberto, vai para o **Caixa geral** ("Acerto de caixa já fechado"). Pix e cartão não mexem em gaveta. Se a gaveta não tiver dinheiro bastante para devolver, o Rustinho recusa e nada muda. Venda do caixa que ainda está aberto: como sempre.
- **Caixa aberto em outro computador (0.9.19):** a mesma regra vale quando a operação é de um caixa que está **aberto em outro computador**: a gaveta de lá nunca muda (no resumo de lá aparece "Desfeitas depois do fechamento ou em outro computador"); o dinheiro sai (ou entra) na gaveta aberta deste computador ou no Caixa geral. O estorno de um pagamento que saiu da gaveta de outro caixa também volta na gaveta aberta deste computador (sem ela, no Caixa geral).
- **Operação ligada a um registro que ainda espera a troca de dados (0.9.19):** cancelar a venda, estornar o recebimento ou a compra e abater o crediário numa devolução conferem antes os cheques, as parcelas e as contas ligadas. Se algum ainda espera a troca de dados (ou ficou inconsistente), nada é feito e o Rustinho diz qual registro é; faça de novo quando a troca terminar.
- **Rustinho portátil (para testar no Windows sem instalar):** um ZIP com tudo dentro. O arquivo `rustinho-portatil.txt` ao lado do `rustinho.exe` liga o modo portátil: os dados e os backups ficam na pasta `dados`, dentro da pasta do ZIP; o Rustinho instalado no computador não é aberto nem mudado; a troca de dados só conversa com outro Rustinho portátil (portas 47820 e 47821, e outra chave, mesmo com a mesma senha da rede). Para apagar o teste, apague a pasta. Instruções no `LEIA-ME.txt` do ZIP. *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Troca de dados:** uma configuração que é só deste computador (a identidade do caixa, a senha da rede) não é mais aceita se chegar pela rede; as da loja continuam chegando. *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Compras:** quando a compra muda o custo e o preço fica, o % de lucro abaixo do custo sai com o arredondamento certo.

### Novo na versão 0.9.13

- **Senhas:** só o tamanho é exigido (na 0.9.13 o mínimo era 4 para todos; na 0.9.19-dev.2 o gerente passou a exigir 8, e na 0.9.19 Beta voltou a 4, com a recomendação de uma senha maior; máximo 128 numa senha nova). Ninguém é obrigado a trocar a senha que já tem.
- **CNPJ com letras** (CNPJ alfanumérico, que a Receita dá desde julho de 2026): aceito nos cadastros, no CNPJ da loja, na busca e nas notas de compra pelo XML (a chave de acesso pode ter letras).
- **Painel → Resultado (DRE):** a DRE gerencial do período (hoje, 7 dias, mês atual, mês anterior, ano ou datas escolhidas), com comparação, pendências, os últimos 12 meses e as despesas por categoria. Toque numa linha para ver os lançamentos que formam o total. **Imprimir** gera o PDF. É um **resultado gerencial estimado**: não substitui a contabilidade nem a DRE oficial.
  - **Pendências** deixam o resultado incompleto, nunca viram zero: peça vendida sem custo, despesa sem categoria (ou categoria sem classificação), conta sem mês de referência, classificação não confirmada, contas mensais fora de um período menor que um mês, nenhum imposto lançado no mês.
  - **Classificar categorias:** em que linha da DRE entra cada categoria (despesa fixa, variável, tributos sobre as vendas, financeira...). A de fábrica é só uma sugestão: **confira com o contador** e marque a confirmação.
  - **Metas:** mensais ou semanais, da loja ou de cada vendedor (vendas líquidas, lucro bruto, margem ou quantidade de vendas), com o realizado e o percentual.
- **Painel → Peças e vendedores:** as peças que mais venderam por quantidade, por receita, por lucro e por margem (separados: vender mais não é lucrar mais) e o desempenho de cada vendedor.
- **Painel → Resumo:** "Vendas" agora são as vendas líquidas (já com desconto); as devoluções aparecem à parte. O lucro do mês vem da DRE: peça sem custo deixa o lucro **incompleto** (antes contava como lucro inteiro). Para o gerente, aparecem também despesas, resultado estimado, ticket médio e os avisos.
- **Contas a pagar → Mês de referência:** o mês a que a conta se refere (o aluguel de outubro pago em novembro é de 10/aaaa). Vazio = o mês do vencimento (e a DRE avisa). A comissão fechada já vem com o mês certo.
- **Permissão nova do gerente: Resultados** (lucro, custos, despesas, DRE e metas). De fábrica só o gerente vê; dá para liberar para todos em Configurações → Gerente. Sem ela, o caixa vê no Painel só vendas, quantidade e ticket.
- **Regras da DRE** (detalhes em `docs/DRE-gerencial.md`): venda a prazo entra uma vez, na data da venda; receber a parcela não é receita nova; pagar uma conta não cria outra despesa; compra de mercadoria entra pelo custo quando a peça é vendida; venda cancelada depois continua no mês dela e o cancelamento entra no mês em que aconteceu; taxas da maquininha precisam ser lançadas como despesa.
- **O caixa e os custos:** o caixa continua cadastrando peças e lançando compras, mas no cadastro e na consulta **não vê o custo nem o % de lucro** (nem o custo no histórico da peça, nem o lucro sugerido nas Configurações, nem o dinheiro parado do Estoque). Na **compra** ele vê o custo de cada item, e a peça nova sai com o preço pelo lucro sugerido. Quem vê o custo na compra e conhece o preço pode calcular a margem de cabeça: é uma limitação aceita pela loja, para não atrapalhar a conferência; o Rustinho não mostra o %.
- **Preço de venda:** mudar o preço de uma peça já cadastrada (qualquer tabela, a oferta ou o "preço na hora da venda", com custo ou sem), o % de lucro ou o lucro sugerido das tabelas pede a senha do gerente, sempre, e fica no histórico. Quem não vê os custos não vê a conferência dos preços: para voltar a acompanhar a tabela ou mudar o lucro sugerido, um gerente entra e confere. Cadastrar peça nova com preço não pede. Desconto na venda é outra coisa: segue o desconto máximo e as permissões de sempre.
- **Senha do gerente no aperto:** para **olhar** uma tela do gerente (Financeiro, Usuários, Resultados, Configurações, Backup, pílula Gerente), a senha vale só para ler aquela tela, até sair dela; cada uma pede a sua (a das Configurações não abre o Backup nem a pílula Gerente). Para **gravar** (lançar, pagar, estornar, cancelar, ajustar, salvar), a senha vale só para aquilo, com aqueles dados, uma vez: mudou um dado, pede de novo; se der erro, dá para tentar de novo a mesma coisa. A senha não fica guardada em lugar nenhum; o histórico diz quem liberou o quê.

### Novo na versão 0.9.12

- **Versão 0.9.12:** é a 0.9.11 com a conferência da assinatura digital das notas de compra (veja "Compras pelo XML" e a "Autorização da SEFAZ", acima). O restante do que está descrito na 0.9.11 vale igual. A autorização automática da SEFAZ **ainda não existe**: o gerente confere no portal.

### Novo na versão 0.9.11: gerente, modo escuro e mais segurança

- **Modo escuro:** no topo da tela inicial, a pílula pequena do **sol** (fundo cinza de sempre) e da **lua** (fundo preto, bom para tela AMOLED). Vale só para o aparelho onde foi escolhido. Impressão e PDF continuam em folha branca.
- **Gerente e caixa:** quem configurou a loja é o gerente; os outros usuários são caixa. Só o gerente cancela venda, estorna, ajusta estoque, faz backup e restaura, mexe nas configurações da loja, nos usuários e no Financeiro. Quando o caixa precisa de uma dessas, o gerente digita a senha dele na hora ("Senha do gerente"), sem trocar de usuário.
- **Quem parou de usar o Rustinho:** quem não é gerente e passa 180 dias sem entrar em nenhum computador da loja sai dela: não entra mais e some da lista de entrada. Nada do que a pessoa fez é apagado, e o nome dela continua nas vendas, nas comissões e nos relatórios. Nos 15 dias antes, o gerente recebe um aviso por dia, com o botão **Manter a conta**, que recomeça a contagem. Se a pessoa entrar em qualquer computador, a contagem também recomeça. Gerente nunca sai por falta de uso.
- **Pílula Gerente** (em Configurações, só para o gerente): quem é gerente e, com marcas de sim/não, o que fica só para o gerente. A loja sempre fica com pelo menos um gerente. O caixa vê nas Configurações só o que é do aparelho (nome do caixa, impressora e a própria senha).
- **Senhas erradas:** depois de 5 erros seguidos, o Rustinho espera 30 segundos, mesmo que fechem e abram o programa.
- **Android de 32 bits e celulares com vídeo PowerVR** (como o Moto e6i): as telas são desenhadas pela CPU, porque a placa de vídeo deles trocava as cores e sumia com as letras. A câmera do leitor mostra a imagem em preto e branco, o que basta para o código de barras.
- **Assinatura do APK:** o APK agora tem a chave só da loja. **Quem tem a 0.9.1 ou anterior no celular precisa desinstalar o Rustinho antes de instalar a 0.9.11** (uma vez só; os dados do celular se perdem, então faça o backup antes se precisar).
- **Troca de dados entre caixas:** a chave da rede é tirada da senha com Argon2id (mais difícil de adivinhar). O formato da troca mudou (protocolo 3): **atualize todos os caixas juntos**. Um caixa com versão diferente é recusado com aviso ("o outro caixa está com outra versão"), sem receber nem gravar nada pela metade; os dados dele continuam guardados e vão quando ele for atualizado. Um caixa com o relógio errado aparece com aviso em "Caixas da loja", mas **o relógio não decide mais nada**: uma alteração feita depois de ver a outra sempre vale, mesmo com a hora errada. O registro de alterações tira de tempos em tempos os dados das versões velhas (fica só o "esqueleto": quem veio antes de quem). Enquanto um backup é restaurado, a troca de dados espera. *(Até a 0.9.18; a partir da 0.9.19 a entrada é pelo convite.)* <!-- histórico -->
- **Backup sem "senha do backup":** as cópias saem sempre trancadas e **para restaurar é pedida a senha de um gerente** (a de agora deste caixa, ou a que o gerente tinha quando a cópia foi feita, num computador novo). O backup automático continua sem ninguém digitar nada. Quem copiar o banco não abre os backups sem a senha de um gerente. **A proteção é do tamanho da senha do gerente:** com 4 números, ela se descobre testando; para proteger de verdade, use 8 ou mais letras e números. Backups de antes da 0.9.11 abrem com a senha do backup daquela época.
- **Diferenças entre caixas** (pílula Gerente): quando dois caixas mexem na mesma coisa sem um ver o do outro, uma fica valendo (a de mais alterações seguidas; empate, a de identificador maior, igual em todos os caixas) e a outra aparece na lista, **guardada**, com o que mudou e quais caixas. Se não der para saber qual veio depois, também aparece ("ordem incerta"). Nos cadastros (peças, clientes, tabelas), o gerente escolhe **Usar a do outro caixa** ou **Deixar como está**; a escolha vai para os outros caixas, que fecham a mesma diferença sozinhos. Com muitas na lista, **Deixar todas como estão** resolve de uma vez (as versões continuam guardadas na lista dos resolvidos). Reenvio e backup restaurado não repetem o aviso. Também aparece ali quando o mesmo orçamento virou venda em dois caixas sem rede (cancele a que sobrou) e quando a loja ficou sem gerente depois da troca de dados (o usuário mais antigo volta a ser gerente). Um aviso no Início chama o gerente.
- **Peça cadastrada duas vezes (0.9.19):** em **Simultaneidade › Duplicatas › Códigos das peças** aparecem também as peças com o **mesmo código original e a mesma marca** (pode ser a mesma peça cadastrada duas vezes; marca diferente é outra peça). Em cada grupo, o gerente toca em **Juntar nesta peça** na que deve ficar. A pergunta mostra o que é diferente entre elas (preços, custo, fiscal, local...) e avisa que não dá para desfazer; se o **fiscal** for diferente, o botão pede a confirmação de que o fiscal da peça que fica está certo. Ao juntar: ficam os dados da peça escolhida; o **estoque** da outra passa para ela (no relatório de estoque, a passagem aparece com a data do último movimento da peça juntada); o código interno da outra vira **código antigo** (a etiqueta velha acha a peça que ficou); os códigos de barras, os códigos dos fornecedores, as aplicações e os equivalentes passam sem repetir; as encomendas não entregues, as compras em rascunho e os orçamentos abertos passam também. A peça juntada sai da busca e não volta a ficar ativa pela ficha. A ficha da peça que ficou diz com quais foi juntada, e o histórico dela inclui o das juntadas. Devolução, cancelamento ou estorno de uma venda antiga da peça juntada entram na peça que ficou.
  - **Com vários caixas:** se alguma coisa da peça juntada chega de outro caixa depois (uma venda feita sem rede, por exemplo), ela aparece em **Peças juntadas que ainda pedem o gerente**, e **Completar a junção** passa o que sobrou. Enquanto isso, a venda, a compra e o estoque já vão para a peça que ficou. Se dois caixas sem rede juntarem a mesma peça em peças **diferentes**, aparece **Junção em disputa** em Diferenças entre caixas, com um botão **Fica em…** para cada peça: o estoque segue a escolha, sozinho. Se duas peças forem juntadas **uma na outra** em caixas sem rede, aparecem como **círculo**: toque em **Reativar esta peça** na que deve ficar e depois em **Completar a junção** na outra.
- **Código do fornecedor ligado a peças diferentes em caixas sem rede (0.9.19):** se dois caixas sem rede ligarem o mesmo código de um fornecedor a peças diferentes (ou à mesma peça com quantidades por embalagem diferentes), depois da troca de dados aparece **Código do fornecedor em disputa** em Diferenças entre caixas. Enquanto o gerente não escolher, a compra com esse código **não liga sozinha** (o item vira pendência com as duas peças para escolher) e a ficha não muda esse código. O gerente escolhe com **Usar a do outro caixa** ou **Deixar como está** (a escolha vai para os outros caixas); se for a mesma peça cadastrada duas vezes, **São a mesma peça: juntar** junta as duas, e a disputa acaba. "Deixar todas como estão" não fecha essa diferença.
- **Parcela recebida ou conta paga mais de uma vez em caixas sem rede (0.9.19):** a diferença mostra uma **compensação pronta** quando ela é exata (estornar o recebimento ou o pagamento que sobrou, o mais novo, do valor que passou). O gerente lê a proposta e confirma com **Fazer a compensação**; o estorno fica no histórico, e o dinheiro em espécie volta ao cliente pela gaveta aberta deste computador (sem caixa aberto, pelo Caixa geral). Sem uma compensação exata, o gerente confere com o cliente ou o fornecedor e estorna pela tela do Receber ou do A pagar, como antes. **Vale-troca usado além do valor:** a compensação pronta lança a diferença como dívida do cliente no crediário (vale com cliente cadastrado) ou registra que a loja assumiu a diferença (vale sem cadastro); o gerente confirma, e o vale fica acertado em todos os caixas.
- **Um Rustinho de cada vez:** abrir o Rustinho duas vezes no mesmo computador mostra um aviso (dois abertos ao mesmo tempo poderiam estragar uma restauração). Se a pasta dos dados não aceitar essa trava (pasta de rede, por exemplo), o Rustinho não abre e pede uma pasta do próprio computador. **Os caixas não devem dividir um banco numa pasta de rede**: cada caixa tem o seu banco, na pasta dele, e eles trocam dados pela rede da loja. Para mudar de pasta: (1) no caixa antigo, faça um backup e confira ("Conferir" no Backup); (2) instale/abra o Rustinho no computador, com a pasta local; (3) restaure o backup conferido. O Rustinho nunca move nem apaga o banco sozinho. Ao fechar, ele para a troca de dados e espera as tarefas terminarem antes de soltar o banco; se alguma não terminar no prazo, a trava fica até o programa fechar de vez (outro Rustinho no mesmo banco é recusado em vez de gravar junto).
- **Dados só do usuário:** no Linux e no Android, a pasta dos dados, o banco, o registro de falhas e os backups ficam só para o usuário do computador (outros usuários do mesmo computador não leem).
- **Registros incompletos entre caixas:** em "Caixas da loja", cada registro que aponta para algo que falta aparece numa lista, com o que é, desde quando e o que fazer: **espera** (ainda não chegou de outro caixa; resolve sozinho quando chegar), **apagado** (foi apagado em um caixa: abra o registro e corrija) ou **não bate** (não chegou em 24 horas, ou o registro de alterações diz que existe e a tabela não tem: confira os caixas e chame quem cuida do sistema). Os dois últimos aparecem em vermelho e num aviso do Início. Nada é apagado para esconder a diferença.
- **Mesmo orçamento vendido em dois caixas sem rede:** não tem como impedir enquanto os caixas estão desligados um do outro. Quando eles voltam a conversar, a pílula Gerente mostra as duas vendas; cancele a que sobrou.
- **Mesma peça devolvida em dois caixas sem rede:** também não tem como impedir enquanto estão desligados um do outro (o mesmo quando um devolve e o outro cancela a venda). Quando eles voltam a conversar, se as peças devolvidas passam das vendidas, a diferença **Peças devolvidas a mais** mostra o que cada caixa fez. Se não passam (por exemplo, uma peça de duas em cada caixa), não aparece aviso, porque pode ser o certo: confira as devoluções da venda em **Trocas e devoluções**. O gerente confere com o cliente e as peças na prateleira; se foi uma devolução só, desfaz a que sobrou em **Trocas e devoluções**, e o estoque e o valor se acertam.
- **Mesma compra lançada em dois caixas sem rede:** cada lançamento soma as peças ao estoque e cria as contas em A pagar. Quando eles voltam a conversar, a diferença **Compra lançada mais de uma vez** avisa o gerente nos dois. Se a mercadoria chegou uma vez só, cancele as contas repetidas em **A pagar** e acerte o estoque dessas peças.
- **Mesma compra estornada, mesma venda cancelada ou mesma devolução desfeita em dois caixas sem rede:** cada caixa mexeu no estoque uma vez. Quando eles voltam a conversar, uma diferença avisa o gerente em todos: **Compra estornada mais de uma vez**, **Venda cancelada mais de uma vez** ou **Devolução desfeita mais de uma vez**. Ela diz em que caixas foi e o que conferir: as peças na prateleira e, se houve dinheiro, a gaveta. Nada é desfeito sozinho.
- **Dois avisos da mesma venda:** **Entendi** resolve só o aviso que você leu. O outro continua na lista até você ver, em todos os caixas.
- **Vendas, pagamentos e recebimentos não são reescritos:** cancelar e estornar marcam o registro (quem, quando e por quê) e o valor original continua; a troca de dados não resolve diferença sobrescrevendo dinheiro.
- **Backup restaurado num caixa (ou computador trocado, ou banco copiado à mão):** cada banco tem uma "geração" e cada caixa guarda, para cada outro, até onde já recebeu e qual foi a última alteração recebida. Se o outro voltou para trás, a conta não bate e os dois recomeçam do zero entre si: recebem tudo de novo, e o que já tinham é reconhecido pelo identificador e não é aplicado outra vez (vendas não duplicam, o que foi apagado não volta). O caixa restaurado recebe de volta tudo o que perdeu, inclusive o que ele mesmo tinha feito depois do backup, e os outros continuam recebendo dele as alterações novas.
- **Dois gerentes decidiram diferente sobre a mesma diferença** (sem rede): vale "Usar a do outro caixa", porque ela grava uma alteração nova feita sobre a que valia; a decisão de manter fica registrada. A lista mostra quem decidiu o quê e qual versão vale agora, igual em todos os caixas.
- **Servidor da troca de dados:** aparelho que conecta e não manda nada espera numa fila e cai em 2 segundos, sem ocupar vaga; cada endereço tem no máximo 2 conexões; o caixa de verdade continua trocando dados mesmo com muitas conexões assim na rede.
- **Tamanho do registro de alterações:** compactar tira os dados das versões velhas, mas guarda o "esqueleto" de cada versão (cerca de 200 bytes), para os caixas atrasados e os backups antigos se acertarem. No teste com 2.000 peças mexidas 10 vezes, uma peça mexida 3.000 vezes e 500 vendas, o banco ficou com 75 MB depois de compactar; um caixa novo recebeu tudo em 13 segundos. Ainda não há limite para o número de esqueletos (fica para quando houver um jeito seguro de apagar).
- **Código interno das peças sem repetir entre caixas:** cada caixa só dá códigos de uma **faixa de números que é só dele**. As faixas são dadas por um caixa só, o que configurou a loja (loja de antes desta versão: o caixa que nunca trocou dados com ninguém, ou, com vários caixas, o que gravou o nome da loja). O primeiro fica com 1 a 99.999 (ou até cobrir o maior código de números que já existe); cada outro caixa recebe a dele (100.000 a 199.999, 200.000 a 299.999...) na troca de dados, e só depois de receber dá códigos dela. Faltando menos de um décimo, ele pede a próxima. Detalhes:
  - Na peça nova, deixe o **código em branco**: o Rustinho dá o código ao salvar (a tela mostra o previsto). Caixa sem faixa (computador novo antes da primeira troca, ou faixa acabou sem rede): a peça fica com **código a definir** e recebe o código quando a faixa chegar; não sai etiqueta dela antes disso.
  - **Código escrito à mão** nunca pode ser o código atual ou antigo de outra peça. Só com números, tem de ser da faixa deste caixa (no caixa que dá as faixas, também um número que ainda não é de faixa nenhuma). **Com letras** (ex.: `A-123`) não há faixa que garanta que dois caixas sem rede não escolham o mesmo código, então ele só **vale depois de confirmado pelo caixa que dá as faixas**, que decide numa gravação só: no caixa que dá as faixas vale na hora (e numa loja de um caixa só, também); nos outros, a peça fica **esperando** até a peça chegar ao caixa que dá as faixas na troca de dados. Enquanto espera, a peça **vende e é achada pelo nome**, mas **a etiqueta não sai** e **o leitor não acha a peça por esse código** (a venda avisa e deixa escolher pela lista). Se dois caixas cadastraram o mesmo código sem rede, **só um confirma** (o da peça criada primeiro); o outro continua esperando, com o conflito na pílula **Gerente › Códigos das peças**, e o gerente resolve com **Dar código novo** (o código que nunca foi confirmado não fica guardado como antigo). Nenhum código é trocado sozinho, e os códigos que já existiam antes desta versão continuam valendo. Sem o caixa que dá as faixas por perto, o código com letras fica esperando (a peça segue vendendo).
  - **Backup restaurado, banco copiado ou levado para outro computador:** o caixa não usa mais a faixa de antes (não dá para saber até onde ela foi usada) e pede outra. Um arquivo ao lado do banco (`rustinho.db.codigos`) guarda até onde o caixa foi; não apague. As faixas nunca são liberadas de novo, nem quando um caixa fica muito tempo sem rede.
  - **Banco copiado inteiro para outro computador (o banco e o `rustinho.db.codigos` juntos, no mesmo caminho):** os arquivos são iguais aos do caixa de origem, então só a **identidade do computador** (a que o sistema dá a ele; o Rustinho guarda só uma impressão digital dela no banco) mostra que é uma cópia. Se a identidade for outra, ou o sistema não informar a identidade, o caixa **não dá código nenhum** (as peças novas ficam com código a definir), **não distribui faixa**, **não aceita código só de números** e, no caso de cópia, **não troca dados com os outros caixas**, até o gerente usar **Registrar como caixa novo** em **Gerente › Códigos das peças**. O registro dá um identificador novo ao caixa e uma geração de códigos nova; ele pede uma faixa nova ao caixa que distribui e **nunca usa a faixa do caixa de onde veio a cópia**. Bancos de versões antes desta conferência pedem uma vez que o gerente confirme **Este é o computador de sempre deste caixa**; restaurar um backup (ação do gerente) passa a ser deste computador. Voltar uma cópia para o computador de origem não tira o bloqueio sozinho. Troca de placa-mãe ou de sistema pode mudar a identidade: o caminho é o mesmo (**Registrar como caixa novo**).
  - **Códigos repetidos de antes** (ou de duas lojas juntadas) **não são trocados sozinhos.** Na pílula **Gerente › Códigos das peças** aparecem os códigos que levam a mais de uma peça (também código de barras repetido e o código antigo de uma igual ao de outra), com **Abrir** e **Dar código novo** (o código de antes fica guardado: a etiqueta velha ainda acha a peça). O leitor, a busca e o Enter da venda **mostram as peças e perguntam qual é**; a etiqueta dessas peças não sai até resolver. Um aviso no Início chama o gerente.
  - **Enter na venda:** só entra direto o código exato de uma peça só. Para um nome, o Enter escolhe a peça marcada na lista que já estava na tela; se a lista ainda não tinha aparecido para o que foi digitado, ela aparece e o próximo Enter escolhe.
  - **Código de clientes e fornecedores** (mesma faixa do caixa, contagem própria): deixe o código em branco e o Rustinho dá o próximo da faixa deste caixa (a tela mostra o previsto). Numa loja de um caixa só continua 1, 2, 3...; os códigos que já existem **não mudam** e o próximo vem depois do maior. Caixa sem faixa, ou bloqueado (cópia do banco): o cadastro fica com **código a definir** e recebe o código quando a faixa chegar, sem mudar mais nada. Código escrito à mão: só com números, tem de ser da faixa deste caixa (como nas peças); **com letras** só vale depois de **confirmado pelo caixa que dá as faixas**, como nas peças: numa loja de **um caixa só** vale na hora; com **vários caixas**, o cadastro fica *aguardando confirmação* (a lista marca o código com “(?)” e a ficha avisa) até o caixa que distribui receber o cadastro. Enquanto espera, o cadastro é achado pelo nome e funciona normalmente (vendas, débitos e notas usam o cadastro, não o código), mas o código **não vale como único**. Se dois caixas sem rede escolherem o mesmo código, o mais antigo fica com ele; o outro continua esperando e o gerente o vê em **Gerente › Códigos** (com o nome do cadastro que já tem o código) e usa **Dar código novo**. Nenhum código é trocado sozinho e os que já existiam antes desta versão valem como confirmados. Uma pessoa com código repetido continua podendo ser alterada, e mudar só o código de um cadastro agora é gravado (e passa pela mesma confirmação). Um cadastro feito num banco copiado, antes do registro como caixa novo, fica com o identificador de antes: o gerente usa **Dar código deste caixa a todos os cadastros a definir**.
  - **Importar os XMLs das notas do sistema antigo** deve ser feito **no caixa que dá as faixas**: lá os códigos de números da nota são mantidos; em outro caixa, os códigos só de números da nota são trocados por códigos da faixa dele (os com letras seguem a confirmação acima).
  - **Se o caixa que dá as faixas quebrar e não voltar**, o gerente usa **Este caixa passa a distribuir as faixas** em outro caixa. É seguro quando o caixa antigo realmente não volta: o novo pula 20 faixas (2 milhões de códigos) para não cruzar com alguma que o antigo tenha dado e ainda não tenha chegado; se o antigo voltar e distribuir ao mesmo tempo, as faixas cruzadas aparecem em vermelho no Gerente e nenhum caixa dá código no pedaço cruzado. Antes, troque dados com o máximo de caixas, para o novo conhecer as faixas já dadas. Os códigos que já existem não mudam.
  - A pílula também mostra a conferência dos códigos feita quando as faixas começaram (quantas peças, maior código, acima de 99.999, com letras, com zero na frente, repetidos).
- **Erro grave:** se o Rustinho tiver um erro interno no meio de uma operação, nada mais é gravado até fechar e abrir de novo (as consultas continuam). Confira se a última operação foi gravada antes de repetir.
- **Compras pelo XML:** só entra NF-e de venda do fornecedor para a loja (nada de nota de devolução, complementar ou de outro CNPJ, quando o CNPJ da loja está preenchido). **Assinatura digital (PEND-09):** o Rustinho recalcula o resumo do conteúdo da nota, confere a assinatura RSA com o certificado do emitente e a cadeia desse certificado até uma raiz da ICP-Brasil (as raízes aceitas estão no programa e foram conferidas pelo pacote oficial do ITI), na data de emissão **e** na de recebimento. O certificado tem de ser A1 ou A3 de assinatura, do próprio emitente (mesma raiz do CNPJ). Qualquer mudança no conteúdo assinado (quantidade, valor, descrição...) é recusada. **O que ainda não é provado:** que a SEFAZ autorizou a nota (o protocolo que vem no XML não é assinado): por isso a conferência do gerente antes de lançar (item 7 acima). Também não se confere se o certificado foi revogado depois (precisaria de internet). Compras importadas antes desta versão aparecem com "Importada antes da verificação da assinatura digital" e continuam lançáveis. Os arquivos escolhidos (XMLs soltos, .zip e .rar) têm limite total de 512 MB no computador e 128 MB no celular; uma pasta com arquivos demais para cedo, com aviso.
- **Venda e contas:** não vende duas vezes o mesmo orçamento, confere se o cliente ainda existe e recusa quantidades, preços e totais absurdos (acima de R$ 99 bilhões por campo), sem gravar nada pela metade. "1.2.3,45" e "," sozinha não são mais aceitos como número.
- **Registro de falhas:** erros internos ficam em `registro/rustinho.log`, na pasta dos dados, sem nada do que foi digitado (nem a mensagem do erro, que poderia ter um dado): só o lugar no programa.

### Novo na versão 0.9.1: cadastro para qualquer loja

- **Câmera da venda:** o botão de câmera no fim da busca do Vender (e de Peças) voltou a abrir a câmera no celular.
- **Unidade de medida:** o botão ao lado da unidade abre a lista pronta (UN, PC, JG, KIT, PAR, CX, PCT, KG, G, LT, ML, MT, CM, M2, M3...), sem repetidas. Dá para criar a sua ali mesmo (ex.: QD, Quadrado de 10x10). Ao importar XML, as repetidas se juntam sozinhas (PCS e PEC viram PC; KGL vira KG; L vira LT; M e MET viram MT).
- **Venda por KG (ou litro, metro):** as unidades marcadas como "quebrado" aceitam vírgula na venda (`0,350*arame`). As outras vendem só inteiro: o Vender avisa se alguém digitar 1,5 de uma peça.
- **Serviço:** no cadastro, a pílula **Serviço (sem estoque)**: mão de obra, instalação, frete... Entra na venda pela busca, como uma peça, mas não mexe no estoque nem aparece na reposição.
- **Oferta:** em Preços, **Em oferta** com o preço e até quando (sem data, vale até desmarcar). Na venda, entra no lugar do preço da primeira tabela; vencida, volta o preço normal. A busca mostra "oferta" ao lado do preço.
- **Preço na hora da venda:** para o que não tem preço fixo; o Vender pede o preço.
- **Tamanhos e cores:** em produto já salvo, **Tem outros tamanhos ou cores?** cria o próximo (P, M, G; 38, 40; Azul, Preto) copiando tudo, com código próprio e estoque zero. Na ficha, as pílulas da grade mostram o estoque de cada um; toque para abrir.
- **Fiscal para a nota, em pílulas:** ICMS (como antes), **PIS/Cofins** (as tabelas de CST completas, alíquota e natureza da receita), **IPI** (CST, alíquota ou valor fixo, enquadramento e selo) e **Combustível** (código ANP, GLP, gás natural, partida, CODIF, biodiesel, CIDE e origem). No serviço, **ISS** (código do serviço, CNAE, NBS, alíquota, exigibilidade e descrição).
- **Fiscal (no Início):** mostra as notas que o Rustinho vai emitir (NF-e, NFC-e, NFS-e e MDF-e) como "em breve". Por enquanto, as notas continuam no sistema de hoje.

### Novo na versão 0.9.0: Rustinho no celular (Android)

- **App de Android** (Android 9 ou mais novo, celulares de 64 bits): faz tudo o que o computador faz, com as mesmas cores e pílulas. As telas viram uma coluna só, que se rola como um feed; onde o computador mostra duas partes lado a lado (ex.: Caixa, Compra, Ordem de serviço), o celular mostra pílulas para trocar de parte.
- **Deitado também:** é só virar o celular. Com a tela deitada, os campos ficam lado a lado.
- **Câmera como leitor:** no Vender e em Peças, o botão de câmera no fim da busca lê o código de barras da embalagem ou da etiqueta (EAN, Code 128, Code 39 e QR).
- **Voltar do celular** faz o mesmo que o Esc: volta uma tela. Na primeira tela, fecha o app (o backup é feito antes).
- **Junto com os caixas:** na primeira vez, escolha "Já uso o Rustinho na loja: juntar" e use o convite que um gerente gera num caixa da loja; o celular precisa estar no mesmo Wi-Fi.
- **Backup:** fica no próprio aparelho. Um computador da loja guarda as cópias de todos os dados, os do celular também.
- **XML, zip e rar:** escolha o arquivo pelo seletor do Android (Downloads, WhatsApp, Drive...). No celular não tem "escolher uma pasta".
- **Telas menores no computador:** a janela do Rustinho também se ajeita quando fica estreita.

### Novo na versão 0.8.0: Windows, AppImage, zip e rar

- **Windows 10 e 11 (64 bits):** instalador com avançar, avançar, concluir. Atalho no menu Iniciar e na área de trabalho, e **Desinstalar o Rustinho** no menu Iniciar. O desinstalador pergunta, em destaque, se apaga também os dados da loja (vem desmarcado).
  - O instalador já libera o Rustinho no firewall do Windows, para os caixas se acharem pelo Wi-Fi.
  - Impressão direta na impressora padrão (Configurações → Impressão).
  - O programa do backup no Google Drive (rclone) vem junto.
- **Linux:** um arquivo AppImage, que abre sem instalar (com o rclone junto).
- **Zip e rar:** onde o Rustinho aceita XML (Compras e Importar XML de Peças, Clientes e Fornecedores), aceita também `.zip` e `.rar` com os XMLs dentro, e pastas. Um zip com várias notas vira várias compras de uma vez; cancelamentos e cartas de correção que vêm junto são pulados.

### Novo na versão 0.7.0: Backup

- **Configurações → Backup.** Uma cópia por dia, no horário escolhido (18:00 se ninguém mudar), e outra ao fechar o Rustinho. Se o computador ficar desligado no horário, a cópia sai na próxima vez que abrir. Nada trava o caixa: a cópia roda em segundo plano.
- Cada cópia é **conferida**: o Rustinho abre o arquivo e verifica o banco. Cópia que não abre é apagada e vira aviso.
- **Senha do backup** (a mesma em todos os caixas): a cópia sai trancada (ChaCha20-Poly1305). **Anote a senha num papel e guarde fora da loja: sem ela o backup não abre.** (Desde a 0.9.11 não tem mais senha do backup: restaurar pede a senha de um gerente.)
- **Guardar:** 30 dias (dá para mudar). De cada dia fica a cópia mais nova; as 3 mais novas nunca são apagadas.
- **Pasta:** a pasta `backups` ao lado dos dados (veja "Onde ficam os dados"; dá para trocar, ex.: um HD externo).
- **Na 0.9.19 Beta, o Google Drive está desligado: ele volta na versão 0.9.20.** As cópias ficam neste computador e no pen drive. Num computador novo (ou reinstalado), a primeira tela oferece "Restaurar de um pen drive ou outra pasta". O que segue vale de novo a partir da 0.9.20.
- **Google Drive** (grátis, 15 GB sobram muito):
  1. O programa que leva os arquivos (rclone) já vem no instalador do Windows e no AppImage. Compilando no Linux, instale o `rclone` pelo gerenciador de pacotes.
  2. Em Backup, clique em **Conectar ao Google Drive** (até a 0.9.1, antes era preciso criar a senha do backup). O navegador abre: entre na conta do Google e clique em **Permitir**. O Rustinho não vê a senha do Google e só enxerga os arquivos que ele mesmo mandar (pasta "Rustinho Backup").
  3. Pronto: cada cópia do dia vai também para o Drive. Faça isso em um caixa só (o que fica mais tempo ligado).
- **Restaurar:** escolha a cópia na lista (deste computador ou "Abrir outro arquivo…" de um pen drive; na 0.9.20, também do Google Drive). Antes, o Rustinho guarda uma cópia de agora ("antes de restaurar"), então dá para desfazer. O nome do caixa, a sincronização e os ajustes do backup deste computador ficam como estão. Com a sincronização ligada, os outros caixas mandam de volta o que mudou depois da data da cópia.
- **Avisos no Início:** quando o último backup falha ou quando passam 2 dias sem backup (e, a partir da 0.9.20, 2 dias sem nada chegar ao Google Drive).
- **Compras:** se o XML não é da loja (outro CNPJ), a nota mostra o aviso e deixa lançar mesmo assim. Sem o CNPJ da loja nas Configurações, lembra de preencher.

### Novo na versão 0.6.0: Ordem de serviço (oficina)

- **Ordem de serviço** (no Início), com o caminho em pílulas: **Orçamento › Em serviço › Pronta › Entregue**.
  1. **Nova OS** (F2): comece pela **placa**. Se o carro já veio antes (ou está no cadastro de um cliente), o Rustinho preenche o carro, o cliente e o celular.
  2. Anote **o que o cliente falou** e, depois, o **diagnóstico** do mecânico.
  3. **+ Peça** procura no estoque (com o preço de revenda, que dá para mudar). **+ Serviço** é a mão de obra: digite o que vai ser feito e o valor. Os serviços mais comuns aparecem em botões (troca de óleo, pastilhas, alinhamento...).
  4. **Mecânico**, **previsão** (Hoje, Amanhã, Em 2 dias, Em 1 semana) e observações.
  5. **Cliente aprovou** → **Ficou pronta** → **Avisar no WhatsApp** (mensagem pronta) → **Entregar e receber**: abre o Vender com as peças e a mão de obra, para receber em qualquer forma (dinheiro, Pix, cartão, crediário, cheque ou vale-troca).
  - As peças **só saem do estoque na entrega**. Se a venda for cancelada, a OS volta para "Pronta" e as peças voltam.
  - A OS impressa (A4) tem o carro, o km, o que o cliente relatou, peças, serviços e a linha para o cliente assinar ("Autorizo..." no orçamento, "Recebi o carro..." na entrega). Recado no pé da OS em Configurações → Impressão (ex.: garantia da mão de obra).
  - Carro novo de cliente cadastrado entra sozinho no cadastro dele. Na OS aparece quando o carro já veio antes.
  - No Início, a faixa **Oficina** avisa dos carros prontos e das OS que passaram da previsão.
- **Serviço na venda:** a venda pode ter mão de obra junto com as peças (vem da OS). O serviço não mexe no estoque.

### Novo na versão 0.5.0

- **Olho (dados escondidos):** nas telas com CPF/CNPJ, custo, lucro, comissões e saldos aparece no canto de cima, à direita, a pílula **Mostrar valores**. O Rustinho sempre abre com tudo escondido (••••). Clicou numa tela, vale para todas até clicar de novo (ou **F12**). Ao trocar de usuário, esconde de novo. O preço de venda continua sempre à vista. Para mudar um campo escondido, é só clicar nele.
- **Painel** (no Início, no lugar de Relatórios), em pílulas:
  - **Resumo:** vendido hoje, no mês (comparado com o mês passado até o mesmo dia) e no ano, lucro do mês, vendas por dia, últimos 12 meses, movimento por hora, como os clientes pagaram, mais vendidos, vendedores e o que há a receber e a pagar. Passe o mouse numa barra para ver o valor.
  - **Clientes:** quem mais compra (30 dias, 90 dias ou 12 meses), quantas compras, a última, a média e se está devendo.
  - **Fornecedores:** de quem a loja mais compra (notas lançadas).
  - **Pagamentos:** o que entra na hora (dinheiro, Pix, débito) e o que entra depois (crédito, cheque, crediário).
- **Trocas e devoluções** (no Início, ou **Devolver ou trocar** na venda):
  1. Ache a venda pelo número do comprovante, pelo cliente ou pela peça.
  2. Digite quantas peças voltam. **Com defeito**: a peça não volta para a prateleira (fica anotado no histórico dela, para a garantia).
  3. Escolha como devolver: **vale-troca**, **dinheiro** (sai da gaveta), **Pix ou cartão** ou **abater do crediário** (se o cliente ainda deve aquela venda).
  4. **Trocar agora** devolve e já abre o Vender com o vale-troca. No **Receber**, o vale aparece em cima e já vem preenchido. Vale maior que a compra: o que sobra continua no vale.
  - O valor de cada peça é o que o cliente pagou, já com o desconto da venda. Comprovante de devolução e vale-troca saem em A4.
  - **Já devolvidas:** reimprimir ou **desfazer** (com motivo). **Vales-troca:** os vales com saldo.
  - A devolução sai do Painel, das comissões, dos mais vendidos e do ritmo de venda. Dinheiro devolvido aparece no fechamento do caixa. Venda com devolução só se cancela depois de desfazer a devolução.
  - **Com vários caixas:** a devolução feita em um caixa entra de uma vez nos outros, quando chega toda. Se alguém tentar devolver ou cancelar a mesma venda, ou receber uma parcela dela, antes disso, o Rustinho avisa que ela está chegando e pede para tentar de novo em instantes; nada do que foi digitado se perde. Se o resto parar de chegar (o caixa que a fez quebrou, por exemplo), depois de um dia o gerente vê o que fazer em **Configurações › Caixas da loja › Pendências da troca de dados**, em cada computador que ficou esperando: a venda só se solta quando ele arquiva a pendência. Se um dia o resto chegar, a devolução entra assim mesmo. Se, enquanto isso, a venda teve outra devolução, o gerente é avisado em **Diferenças entre caixas**: **Devolução que pode ter sido feita duas vezes** ou **Peças devolvidas a mais**. Se a devolução chegou inteira mas não pôde entrar (ficou arquivada), ela vale nos outros computadores: o Rustinho avisa e pede para fazer por lá o que mais for preciso com aquela venda. O lançamento de uma compra segue a mesma regra; a compra cujo lançamento foi arquivado no meio do caminho só pode ser lançada, não mudada nem descartada, e o gerente é avisado se ela ficar lançada duas vezes. Se você não quer ficar com essa compra, lance e depois estorne: as peças e as contas dela saem.
  - **Desfazer uma devolução, cancelar uma venda ou estornar uma compra, com vários caixas:** também entra de uma vez nos outros, quando chega tudo. Até lá, o Rustinho não deixa desfazer, cancelar ou estornar de novo, e também não deixa usar o vale-troca daquela devolução, receber a parcela ou mexer no cheque daquela venda, nem pagar a conta daquela compra: ele diz o que houve e o que fazer. Se o resto parar de chegar, o gerente arquiva a pendência em **Configurações › Caixas da loja** e faz a mesma coisa aqui. Se um dia o resto chegar, o gerente é avisado para conferir. A comissão do período também espera.
  - **Venda feita em outro caixa que ainda está chegando:** uma venda grande pode aparecer aqui antes de todas as partes dela chegarem. Até lá, o Rustinho não deixa cancelar a venda nem devolver peças dela, porque o estoque e o dinheiro sairiam errados: ele avisa e pede para tentar de novo em instantes, sem perder o que foi digitado. Se uma parte dela não puder entrar, o aviso diz onde o gerente resolve; nos outros caixas a venda está inteira.
- **Etiquetas de preço** (botão **Etiquetas** em Peças, no cadastro da peça e na compra lançada):
  - Folhas A4 de etiquetas adesivas: **65**, **33** ou **21 por folha** (tamanhos das Pimaco A4351, A4356 e A4360).
  - Passe o leitor na peça para somar uma etiqueta, ou digite o nome e Enter. Na compra, já vem cada peça com a quantidade que chegou.
  - **Quantidade:** `2500` e `2.500` valem o mesmo. Cada impressão leva **até 5.000 etiquetas**, somando as peças; acima disso, ou com a quantidade pela metade, o Rustinho avisa, guarda o que foi digitado e espera a pessoa acertar para imprimir.
  - **Peça que não sai agora:** depois de imprimir as outras, ela continua na lista **"Não saem agora"** e nos **Rascunhos**. Nesse caso, as que foram para a impressora deixam a lista, para não saírem duas vezes.
  - **Folha já usada:** clique na primeira etiqueta livre no desenho da folha.
  - Nome, preço, código e **código de barras** (o EAN da peça; sem EAN, o código interno). Conferido com leitor: o caixa lê as duas.
  - **Saiu torto?** Ajuste fino em milímetros (fica guardado).
- **Trazer cadastros pelo XML** (botão **Importar XML** em Peças, Clientes e Fornecedores):
  - **XMLs das notas da loja** (exportados do sistema antigo): trazem os **clientes** e as **peças com o código e o último preço da loja**. Esse preço vale como escrito à mão: as tabelas não mexem nele.
  - **XMLs de fornecedores:** trazem os **fornecedores** e as peças com o custo (o código do fornecedor fica ligado à peça) e o preço do lucro sugerido das tabelas.
  - Aceita vários .xml, um **.zip** ou uma **pasta inteira**. Antes de cadastrar, mostra quantos são novos. Nada que já existe é mudado. Precisa do **CNPJ da loja** em Configurações.
  - Quem já está cadastrado só como **cliente** e aparece numa nota de fornecedor passa a ser também **fornecedor**; quem está só como **fornecedor** e aparece como cliente numa nota da loja passa a ser também **cliente** (0.9.19). A prévia mostra quantos passam, e o histórico da pessoa guarda quando e por quê.
  - Só aproveita notas com a **assinatura digital do emitente** conferida (a autorização da SEFAZ não é exigida aqui, porque cadastrar não mexe em estoque, custo nem financeiro). Nota adulterada ou sem assinatura é pulada e aparece nos avisos.
- **Configurações** em pílulas: **Loja**, **Vendas**, **Crediário**, **Impressão**, **Caixas da loja** e **Sobre**.
  - **Crediário:** multa, juros ao mês e **tolerância** (dias de atraso sem cobrar nada), com um exemplo calculado na hora.
  - **Vendas:** validade padrão do orçamento.
  - **Impressão:** recado no pé do comprovante e do orçamento (ex.: regras de troca) e o local da peça (prateleira) no comprovante.
- **Importante com vários caixas:** atualize todos os computadores juntos (a estrutura do banco mudou na 0.5.0 e na 0.6.0; a 0.7.0 não mexe na estrutura).

### Novo na versão 0.4.3: Estoque e encomendas

- **Estoque** (no Início), em quatro partes nas pílulas do topo:
  - **O que comprar:** as **encomendas de clientes** que falta pedir (em verde, à parte) e a **reposição do estoque** por prioridade: *Acabou*, *Acaba em N dias*, *Abaixo do mínimo*. Para cada peça: quanto tem, o ritmo de venda (≈ por mês), **quanto comprar**, o custo estimado e o último fornecedor (com o código dele). **Comprar para N dias** muda conforme a demanda (o Rustinho guarda). **Imprimir lista** sai em A4, separada por fornecedor. **Já pedi** marca a encomenda como pedida.
  - **Encomendas:** *Falta pedir → Pedida → Chegou → Entregue*. Cada linha mostra se está **paga**, se **falta** parte (sinal) ou se **paga na entrega**, e o próximo passo: **Já pedi**, **Chegou**, **Avisar** (abre o WhatsApp com a mensagem pronta), **Vender** ou **Entregar**. **Nova encomenda** para quem paga quando a peça chegar (peça cadastrada ou só a descrição).
  - **Mais vendidos:** 30 dias, 90 dias ou 12 meses, por valor ou por quantidade, com lucro e **curva ABC** (A = as peças que fazem 80% do faturamento).
  - **Parados:** peças com estoque que não vendem nem entram há mais de **180 dias** (dá para mudar), com o **dinheiro parado** pelo custo.
- **Encomendar na venda:** peça sem estoque no carrinho mostra **Encomendar?**. Marcado, a venda pede o cliente cadastrado. No Receber, **Resto na entrega** deixa o que falta do sinal no crediário.
- **Chegada pela compra:** ao lançar a nota (XML), as encomendas daquela peça passam sozinhas para **Chegou**, as mais antigas primeiro. A faixa **Encomendas** do Início lembra de avisar o cliente e do que falta pedir.
- A sugestão olha as vendas dos **últimos 90 dias**. Venda de encomenda não entra no ritmo, e a peça que chegou para um cliente fica guardada para ele.
- Tudo fica registrado com data e hora (até o segundo) e quem fez.

### Novo na etapa 4 (parte B): Financeiro

- **Financeiro** (no Início), em cinco partes escolhidas nas pílulas do topo:
  - **A pagar:** as contas da loja. As **duplicatas da nota de compra** entram sozinhas ao lançar a compra (dá para desmarcar na tela da compra). Aluguel, energia e o resto: **Lançar conta**, em uma ou mais parcelas. **Pagar** inteiro ou em parte, com juros ou desconto, saindo de uma conta da loja ou da **gaveta do caixa** (vira sangria). Pagamento em **cheque** da loja sai no "bom para". **Corrigir**, **Tirar** e **Estornar** pedem motivo. **Categorias** simples (aluguel, energia, impostos...), que dá para renomear ou criar.
  - **Contas da loja:** o **Caixa geral** (cofre) e os bancos, com saldo e extrato. **Entrada**, **Saída**, **Transferir** (ex.: do cofre para o banco) e **Conferir saldo** (o Rustinho lança a diferença como ajuste).
  - **Cheques:** os cheques recebidos, por "bom para". **Depositar** numa conta, **Repassar** (para um fornecedor) ou **Devolvido** (sai da conta e pode virar dívida do cliente no Receber). Os botões menores aparecem ao passar o mouse.
    **Desfazer** volta atrás num depósito ou repasse feito por engano (o cheque volta para a carteira). No cheque
    devolvido, desfaz a devolução: o cheque volta a ficar depositado (ou em carteira), a saída da conta é estornada e a
    dívida lançada no Receber é cancelada. Desfazer a devolução é **sempre do gerente** e fica no histórico; se a
    dívida já recebeu algum pagamento, estorne o recebimento antes.
  - **Fluxo de caixa:** o que entrou e saiu, dia a dia, e os **próximos 30 dias** (crediário e cheques a receber, contas a pagar) começando do saldo das contas.
  - **Comissões:** quanto cada vendedor ganhou no período. Vale a comissão da peça (cadastro da peça) ou a do vendedor (**Usuários → Comissão**). **Fechar** lança a comissão no A pagar.
- **Cheque na venda e no Receber:** forma **Cheque**, com número do 1º cheque, banco e "bom para". Botões **À vista, 30, 30/60, 30/60/90**: os cheques seguintes vêm um mês depois do outro, com o número em sequência.
- **Crediário:** botões **30, 30/60, 30/60/90** para as parcelas.
- **Caixa:** na sangria, escolha para onde vai o dinheiro (Caixa geral, banco ou nenhuma conta).
- **Início:** faixas também para **contas a pagar** de hoje e vencidas e para **cheques bons para depositar**.

### Novo na versão 0.4.1: busca e avisos

- **Busca com um campo só:** digite qualquer código (interno, de barras, original, de similar ou o código que o fornecedor usa), o nome (*óleo*) ou o modelo (*8PK1515*, junto ou separado). Quando acha por um código, aparece um **balão** ao lado do nome dizendo qual: *Cód. barras*, *Cód. original*, *Similar · Fram*, *Fornecedor · Dayco*. Achando pelo nome, não tem balão.
- **Avisos no Início:** faixa arredondada com o que vence hoje e o que está vencido no crediário. Clique para abrir o Receber; **arraste para o lado** para esconder até o dia seguinte.

### Novo na etapa 4 (parte A): crediário

- **Vender no crediário:** no Receber da venda, a forma **Crediário** (só com cliente cadastrado). Dá para dar uma entrada em dinheiro ou Pix e pôr o resto no crediário. Escolha em quantas **parcelas** (até 24) e, se quiser, o **1º vencimento**. Sem data: vence em 30 dias, ou no **dia do convênio** do cliente.
  - Avisa (sem impedir) se o cliente **passou do limite** ou tem parcela **vencida**.
  - O comprovante sai com as parcelas e uma linha para o cliente **assinar**.
- **Receber** (no Início):
  - Em cima: total a receber, **vencido**, vence hoje e próximos 7 dias.
  - À esquerda: quem deve, com os atrasados primeiro. À direita: as parcelas do cliente.
  - Marque as parcelas (ou receba tudo). **Juros e multa** já vêm calculados e dá para mudar ou dar desconto. Pode pagar **parte**: abate da parcela mais antiga para a mais nova. Troco só em dinheiro.
  - **Recibo** em A4, **extrato** do cliente e **estorno** de pagamento (com motivo).
  - **Lançar dívida:** para quem já devia antes (caderninho ou outro sistema), em parcelas.
  - O que entra no crediário aparece no **Caixa** ("Recebido do crediário"), e o dinheiro conta na gaveta.
- **Cliente:** limite de crédito, **dia do convênio** (as parcelas vencem sempre nesse dia) e o botão **Ver o que deve**.
- **Configurações → Crediário:** % de **multa** por atraso e % de **juros ao mês** (padrão 0).
- Venda com parcela já paga não se cancela: estorne o pagamento antes.

## Organização do código

- `base/`: o que todo o resto usa, sem regra da loja: `erro.rs`, `numeros.rs` dinheiro e quantidades, `texto.rs` texto para busca, `documento.rs` CPF/CNPJ/placa, `gtin.rs` código de barras. Conferir com `cargo test -p rustinho-base`.
- `nucleo/`: regras da loja e banco de dados (SQLite), sem interface. Conferir com `cargo test -p rustinho-nucleo`.
  - `pessoas.rs` clientes e fornecedores, `compras.rs` e `nfe_xml.rs` compras pelo XML, `fiscal.rs` regras de ST e CSOSN.
  - `oficina.rs` ordens de serviço, `painel.rs` o Painel, `devolucoes.rs` trocas, devoluções e vale-troca, `etiquetas.rs` etiquetas e códigos de barras (EAN-13 e Code 128), `importar.rs` cadastros pelo XML.
  - `vendas.rs` vendas e orçamentos, `caixa.rs` abertura e fechamento, `impressao.rs` comprovantes em A4, `receber.rs` crediário e contas a receber, `pagar.rs` contas a pagar, `financeiro.rs` contas da loja e fluxo de caixa, `cheques.rs`, `comissoes.rs`, `avisos.rs` faixas do Início, `encomendas.rs` encomendas de clientes, `reposicao.rs` sugestão de compra, mais vendidos e parados, `sync.rs` sincronização entre os caixas.
- `app/cpp/pdf.cpp`: transforma o comprovante em PDF A4 (Qt).
  - `migracoes/` guarda a estrutura do banco. Ao abrir, o Rustinho atualiza o banco da etapa 1 sozinho, sem perder nada.
- `app/`: a janela. `src/` liga o Qt ao núcleo, `qml/` tem as telas e `base/Tema.qml` tem as cores, as fontes e as medidas.
- `app/fontes/`: as fontes do livro (Cormorant Garamond, Source Sans 3 e Source Serif 4) e as do cartão do código de recuperação (Edu NSW ACT Cursive no título, JetBrains Mono no código), com as licenças OFL em `LICENCAS/`. A Cormorant tem os acentos ajustados e números alinhados, como no livro (`preparar_fontes.py`).

## Próximas etapas

O que ainda falta ou não foi resolvido está em [PENDENCIAS.md](PENDENCIAS.md).

- Notas fiscais: NF-e e NFS-e
- Boletos e conciliação bancária
- Garantias e kits de serviço (ex.: revisão com as peças certas)
