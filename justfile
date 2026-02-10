dev:
    pnpm tauri dev

build:
    pnpm tauri build

format:
    pnpm exec oxlint --fix src/
    pnpm exec oxfmt src/
    cd src-tauri && cargo fmt

lint:
    pnpm exec oxlint src/
    cd src-tauri && cargo clippy -- -D warnings
