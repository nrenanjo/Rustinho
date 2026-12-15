# Dicionários incorporados

O núcleo usa, offline, os pares Hunspell de `dicionarios/`. Os arquivos
`.aff` e `.dic` são distribuídos sem alterações. O pequeno complemento de
palavras da T079 está separado no código do Rustinho.

- `pt_BR.aff` e `pt_BR.dic`: VERO, de Raimundo Santos Moura e colaboradores,
  copyright 2006–2013. O aviso original oferece LGPL versão 3 e Mozilla Public
  License. Créditos e aviso completos: `dicionarios/README_pt_BR.txt`.
  Texto da LGPLv3: https://www.gnu.org/licenses/lgpl-3.0.txt
- `en_US.aff` e `en_US.dic`: SCOWL en_US 2020.12.07, de Kevin Atkinson e
  demais titulares listados em `dicionarios/README_en_US.txt`. Esse arquivo
  contém os avisos e as condições de redistribuição, inclusive os do Ispell.
  Ele deve acompanhar integralmente cada cópia dos dados.

Ao distribuir um executável com esses dicionários incorporados, incluir este
README, os dois READMEs originais e o texto integral da licença escolhida para
o VERO junto da documentação do produto. Preservar os avisos de copyright
dos titulares; os arquivos originais continuam disponíveis em `dicionarios/`.
