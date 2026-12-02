# Como contribuir

1. Rode `./scripts/test.ps1` antes de enviar alterações.
2. Código Rust formatado com `cargo fmt`; TypeScript com `tsc --noEmit` sem erros.
3. Toda entrada externa (usuário, pools, APIs) deve ser validada no núcleo Rust.
4. Nunca adicione: mineração oculta, desativação de antivírus, execução sem consentimento, coleta de frase-semente.

## Adicionar uma moeda, pool ou minerador (sem recompilar)
Coloque arquivos JSON em `integrations/` (embutido) ou na pasta `catalog/` dentro da pasta de dados do aplicativo:

- `cryptocurrencies/<id>.json` — veja `integrations/cryptocurrencies/monero.json`. Use `"status": "planned"` até existir perfil validado.
- `pools/<arquivo>.json` — lista de pools; cite a fonte de taxas em `fee_source`; não invente servidores.
- `miners/<id>.json` — repositório GitHub oficial, licença, modelos de nomes de arquivo e SHA-256 da versão fixada.

O catálogo é validado ao carregar (hosts, hashes, consistência). Para novos algoritmos de GPU, implemente um adaptador em `crates/mining` e regras em `crates/hardware/src/compat.rs`.
