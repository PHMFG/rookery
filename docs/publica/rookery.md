A base dos apps by ph, em uma dependência só. Cada parte é ligada por nome.

```toml
[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery" }
```

| Parte | O que traz |
| :- | :- |
| `store` | A biblioteca: guarda, organiza, desfaz, copia e conserta |
| `preview` | Qualquer arquivo como imagem, para mostrar um item grande |
| `search` | A busca por palavras, filtros e significado, com o cliente do indexador. O modelo fica em um programa à parte, o `rookery-indexer` |
| `ui` | As cores, as peças da interface e o mosaico |
| `update` | A atualização com um botão |
| `report` | O relato de quedas, só no Mac |
| `cli` | O que as linhas de comando têm em comum. Não vem ligada |

Uma linha de comando não precisa da interface. Ela liga só o que usa:

```toml
rookery = { git = "https://github.com/PHMFG/rookery", default-features = false, features = ["cli", "search"] }
```
