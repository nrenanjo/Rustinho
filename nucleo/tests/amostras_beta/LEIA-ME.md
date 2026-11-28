# Amostras de antes da Beta (0.9.19, 010, T002, I11)

Bancos **de teste**, gerados pelos **próprios programas publicados** antes da Beta, usados por
`nucleo/tests/migracoes_linhagem.rs` para provar que a Beta os recusa sem mexer em nada (M-30). Os dados são de
mentira: a loja "Loja Teste", a gerente Ana e, numa delas, a operadora Bia.

| Arquivo | `user_version` | Versão que gerou | O que tem |
|---|---|---|---|
| `v0918_estrutura27.db` | 27 | `v0.9.18-dev.3.3.4` (a 0.9.18 publicada) | a loja e a gerente Ana |
| `dev1_estrutura28.db` | 28 | `v0.9.19-dev.1` (a dev.1 publicada) | a loja e a gerente Ana |
| `dev1_wal_pendente.db` com o `-wal` e o `-shm` | 28 | `v0.9.19-dev.1` | a Ana no `.db`; **a Bia só no `-wal`** (gravada com o ponto de controle desligado e copiada com a conexão aberta, como uma venda que o SQLite ainda não passou para o `.db`) |
| `v0918_copia.rbk` | (cópia tipo 3) | `v0.9.18-dev.3.3.4` | uma cópia de segurança de verdade da 0.9.18 (a loja e a gerente Ana, senha `senha-da-ana-1`), feita pelo `backup::fazer` daquela versão. A Beta a recusa sem abrir o corpo (010, T005) |

## Como foram geradas (28/11/2026)
- **As árvores:** `git archive` de cada etiqueta, extraída com `tar -xm`. O "Compiling rustinho-nucleo" de cada versão
  está em `prod13/saidas_bateria/amostras_i11/`.
- **O gerador:** `_reversa_forward/010-0919-beta-descentralizada/evidencias/gerar_amostra_I11.rs`, posto em
  `nucleo/tests/` da cópia. Ele usa só a API pública daquela versão:
  - `computador::definir`;
  - `Banco::abrir`;
  - `config::gravar`;
  - `usuarios::criar` e `usuarios::definir_gerente`.
- **Duas coisas não vêm de onde as amostras foram geradas:**
  - **a identidade do computador** é fictícia: `computador::definir("amostra-beta-i11-ficticia")`, antes de abrir o
    banco;
  - **o `codigos_arquivo`** (o caminho completo do arquivo dos códigos, com a pasta do usuário) virou só o nome
    (`rustinho.db.codigos`), pelo próprio gerador, com `secure_delete` e `VACUUM` antes do ponto de controle. Nenhum
    outro valor tinha o caminho (conferido em todas as colunas de todas as tabelas).
- **A cópia** saiu do gerador `_reversa_forward/010-0919-beta-descentralizada/evidencias/gerar_copia_0918.rs`, que
  também tira o caminho do `codigos_arquivo` antes de fazer a cópia.
- **A integridade foi conferida** (`integrity_check` = ok). Na do `-wal`, a Bia aparece só quando o `-wal` está junto.

## Regras
O teste confere o `SHA256SUMS` antes de usar as amostras e só abre **cópias** delas, numa pasta temporária. Nunca
troque estes arquivos: se precisar de outra amostra, acrescente uma nova e registre a origem aqui.
