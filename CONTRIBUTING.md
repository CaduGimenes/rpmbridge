# Contribuindo

## Ambiente

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rustup webkit2gtk-4.1 xdotool librsvg nodejs npm
rustup default stable
npm install        # instala commitlint, prettier e o hook de commit (husky)
```

## Estrutura

| Caminho                 | O que é                                                                        |
| ----------------------- | ------------------------------------------------------------------------------ |
| `crates/rpmbridge-core` | Lógica sem interface: parsers de telemetria, cálculo dos LEDs, acesso ao sysfs |
| `src-tauri`             | App Tauri: janela, comandos e ponte entre o core e a interface                 |
| `ui`                    | Interface em HTML/CSS/JS puro, sem bundler                                     |
| `packaging`             | Regra udev e arquivos de distribuição                                          |
| `scripts`               | Scripts usados pelo release                                                    |

## Antes de abrir um PR

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npx prettier --check .
```

## Commits e versões

Commits e comentários de código são **em inglês**, no formato
[Conventional Commits](https://www.conventionalcommits.org/), validados pelo commitlint (hook local
e CI). Os PRs são integrados com **squash merge**, então o título do PR vira o commit na `main` e
também precisa seguir o formato.

| Tipo                                                               | Efeito na próxima versão (enquanto 0.x)       |
| ------------------------------------------------------------------ | --------------------------------------------- |
| `fix:`                                                             | patch (0.1.**1**)                             |
| `feat:`                                                            | patch (0.1.**1**); a partir da 1.0, minor     |
| `feat!:` ou rodapé `BREAKING CHANGE:`                              | minor (0.**2**.0); a partir da 1.0, major     |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:`, `build:`, `style:` | entram no changelog, sem nova versão sozinhos |

Exemplos:

```
feat(forza): show current gear in the UI
fix(leds): reconnect when the wheel is plugged back in
```

### Como sai uma release

1. A cada push na `main`, o [release-plz](https://release-plz.dev) abre ou atualiza um PR
   `chore: release vX.Y.Z` com a nova versão no `Cargo.toml` e o `CHANGELOG.md`.
2. Ao dar merge nesse PR, ele cria a tag `vX.Y.Z` e a release no GitHub.
3. O workflow compila o binário no Arch Linux e anexa o `.tar.gz` à release.

Não altere a versão à mão.

## Adicionando um jogo

1. Crie o parser em `crates/rpmbridge-core/src/telemetry/<jogo>.rs`, retornando `Sample`.
2. Adicione a variante em `Game` e um teste com um pacote de exemplo.
3. Documente no README como ligar a telemetria no jogo.
