-- Conservar o nome digitado quando dois caixas criam homônimos sem comunicação.
-- Nunca deduzir o nome de origem retirando números digitados pelo usuário.
ALTER TABLE usuario ADD COLUMN nome_origem TEXT;
