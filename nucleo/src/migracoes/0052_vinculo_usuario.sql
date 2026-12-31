-- Projeção local das decisões assinadas. O registro de contas pode chegar antes dos cadastros.
CREATE TABLE usuario_vinculo (
    anterior TEXT PRIMARY KEY NOT NULL,
    principal TEXT CHECK (principal <> anterior)
);
CREATE INDEX usuario_vinculo_principal ON usuario_vinculo(principal);
