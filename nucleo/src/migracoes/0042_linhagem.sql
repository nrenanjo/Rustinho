-- Retenção permanente. Uma estação ou uma cópia antiga pode regressar sem prazo.
CREATE TABLE trabalho_linhagem (
    id TEXT PRIMARY KEY NOT NULL,
    trabalho_id TEXT NOT NULL,
    raiz TEXT NOT NULL,
    usuario_id TEXT NOT NULL,
    tipo TEXT NOT NULL,
    conferir INTEGER NOT NULL,
    retirada INTEGER NOT NULL,
    chaves TEXT NOT NULL
);
CREATE INDEX linhagem_id ON trabalho_linhagem(trabalho_id);
CREATE INDEX linhagem_raiz ON trabalho_linhagem(raiz,usuario_id,tipo);

-- Marca local. A migração só consulta os metadados das versões.
ALTER TABLE trabalho ADD COLUMN editado_fora INTEGER NOT NULL DEFAULT 0;
UPDATE trabalho SET editado_fora=1
 WHERE EXISTS (SELECT 1 FROM alteracao a WHERE a.tabela='trabalho'
               AND a.chave=json_array(trabalho.id)
               AND a.dispositivo<>coalesce((SELECT valor FROM config WHERE chave='dispositivo_id'),''));
