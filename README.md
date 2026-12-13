# botox

Personal terminal interfaces for work and fun

| interface | premise |
| --------- | ------- |
| `br` | interactive wrapper for `brew` |

## Development

- rustup 1.29.3
- rustc & cargo 1.100.1
- brew (required for `br`)

### Project structure

```
botox
├── .cargo
│   └── config.toml          # target-specific build aliases
├── .github
│   └── workflows
│       └── release.yml      # multiplatform release workflow
├── Cargo.toml               # manifest
└── src
    └── bin
        └── br
            ├── main.rs      # entrypoint and interactive prompts
            ├── brew.rs      # brew subprocess and JSON helpers
            └── targets.txt  # release targets for br
```

### Build from source

Build all binaries in release mode:

```sh
cargo build --release
cargo build-br # build only br
```

Compiled binaries appear in `target/release/` or `target/<target>/release/`.

### Add a binary

1. Create `src/bin/<name>.rs` for a single-file binary or `src/bin/<name>/main.rs` for a multi-file binary.
2. Optionally, add a `[[bin]]` entry in `Cargo.toml`.
3. Add a `src/bin/<name>/targets.txt` file if the binary targets specific platforms.

If `targets.txt` is omitted, the release workflow builds the binary for `darwin/arm64`, `darwin/amd64`, `windows/amd64`, and `windows/arm64`.

## Releases

Push a tag matching `v*` to trigger [`release.yml`](./.github/workflows/release.yml). The workflow builds each binary for its configured targets, packages `.tar.gz` or `.zip` archives, generates `checksums.txt`, and publishes a release.
