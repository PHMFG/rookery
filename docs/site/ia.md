# use com IA

O agente lê os mesmos guias que você. Dê a ele a skill ou o endereço, e peça o app. Os dois são da versão [[versao]] do Rookery.

[[cartao]]

## Skill

Para agentes que leem skills, como o Claude Code. Rode na pasta do seu projeto:

```bash
mkdir -p .claude/skills/rookery
curl -o .claude/skills/rookery/SKILL.md [[site]]/SKILL.md
```

[[copiar a skill]]

[[fim do cartao]]

[[cartao]]

## llms.txt

Para qualquer outro agente. É o índice dos guias, com o endereço de cada um em Markdown.

```text
[[site]]/llms.txt
```

[[fim do cartao]]

## Como pedir

Diga o que o app faz, o que aparece na tela e o que ele guarda. O agente escolhe as peças.

```text
Use a skill rookery. Monte um app para macOS com uma barra lateral
e um mosaico das fotos da pasta que eu escolher. Quero procurar
pelo nome e abrir a foto grande com dois cliques.
```

## O que o agente recebe

| Arquivo | O que tem |
| :- | :- |
| `SKILL.md` | Como começar um app, os passos do trabalho e onde ler o resto |
| `llms.txt` | A lista dos guias, com uma linha sobre cada um |
| `guias/` | Os mesmos guias deste site, em Markdown |
| `guias/referencia/` | Os nomes e os tipos de cada pacote, tirados do código |

## O que conferir

Peça ao agente para rodar `cargo check` a cada parte pronta. Quando ele terminar, abra o app e veja se tudo o que você pediu está na tela: código que compila ainda pode estar incompleto.
