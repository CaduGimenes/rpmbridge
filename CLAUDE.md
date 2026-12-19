# RPM Bridge — instruções para o Claude

Veja README.md (uso) e CONTRIBUTING.md (estrutura, commits, release).

- Comentários de código e mensagens de commit **em inglês**, no formato Conventional Commits.
  Textos da interface ficam em português.
- **Nunca** adicionar `Co-Authored-By` do Claude nem rodapé "Generated with Claude Code" em
  commits ou PRs.
- Versão e CHANGELOG são do release-plz: não editar `version` no Cargo.toml à mão.
- Lógica nova vai no `rpmbridge-core` com testes; `src-tauri` só faz a ponte com a interface.
- O app roda no PC de jogo (CachyOS). No servidor de desenvolvimento, compilar via Docker
  (imagem local `rpmbridge-build`, Arch + Rust + WebKitGTK):
  `docker run --rm -u "$(id -u):$(id -g)" -e CARGO_HOME=/cargo -v rpmbridge-cargo:/cargo -v "$PWD":/src -w /src rpmbridge-build cargo test --workspace`
