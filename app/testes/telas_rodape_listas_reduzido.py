#!/usr/bin/env python3
from telas_rodape_listas import RODADAS, main


if __name__ == "__main__":
    main([RODADAS[i] for i in (4,)], teclado=False)
