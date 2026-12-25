#!/usr/bin/env python3
"""APOSENTADO na 0.9.20 (23/12/2026): os dados da 0.9.19-dev.2.

Este roteiro esperava que a loja da 0.9.19-dev.2 (estrutura 36) abrisse na versão nova. O proprietário decidiu, em
19/12/2026, que, enquanto o Rustinho é experimental, os bancos antigos não são convertidos: desde a estrutura 44, a loja
anterior é recusada, e o arquivo dela não muda. Quem prova a recusa é o teste do núcleo
`beta_recusa_o_banco_antigo_com_dados_e_migra_o_sem_dados` (nucleo/src/dados/banco.rs).

O arquivo fica para o motivo não se perder. Ele não prova nada: sai sempre com 2 (inconclusivo), nunca com aprovação.
"""

import sys

if __name__ == "__main__":
    print("APOSENTADO: a loja da 0.9.19-dev.2 não abre mais nesta versão (decisão do proprietário de 19/12/2026).")
    sys.exit(2)
