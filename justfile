default:
    @just --list

# Prepare development dependencies
setup:
    rustup component add clippy rustfmt llvm-tools-preview
    command -v cargo-llvm-cov >/dev/null || cargo install --locked cargo-llvm-cov
    cargo fetch --locked

# Run the CLI in human mode
run *args:
    cargo run --bin pge-cost -- {{args}}

# Run the CLI in agent mode
run-ai *args:
    AGENT=1 cargo run --bin pge-cost -- {{args}}

# Build the release binary into bin/
build:
    cargo build --locked --release
    mkdir -p bin
    cp target/release/pge-cost bin/pge-cost

# Run the test suite
test:
    cargo test --locked --all-targets

# Apply formatting
fmt:
    cargo fmt

# Fail on unformatted files without rewriting them
fmt-check:
    cargo fmt -- --check

# Run Clippy with warnings as errors
lint:
    cargo clippy --locked --all-targets -- -D warnings

# Require at least 90% line and function coverage
coverage:
    cargo llvm-cov --locked --all-targets --fail-under-lines 90 --fail-under-functions 90

# Validate without modifying files
check: fmt-check lint test coverage

# Remove ignored, reinstallable outputs and expired scratch files
clean:
    #!/bin/sh
    set -eu
    git config --no-includes --file .cleanup --list >/dev/null
    targets=$(git config --no-includes --file .cleanup --get-all clean.path) || test "$?" -eq 1
    printf '%s\n' "$targets" | while IFS= read -r target; do
        case "$target" in
            '') continue ;;
            /*|../*|*/../*|*/..|..|.|./*|*/./*) exit 1 ;;
            */) [ -d "$target" ] && [ ! -L "${target%/}" ] || continue ;;
            *) [ -f "$target" ] && [ ! -L "$target" ] || continue ;;
        esac
        git --literal-pathspecs clean -fdX -- "$target"
    done
    if [ -d .tmp ] && [ ! -L .tmp ] && git check-ignore -q -- .tmp/; then
        find .tmp -xdev -mindepth 1 -maxdepth 1 -type f -mtime +0 -ctime +0 \
            -exec git --literal-pathspecs clean -fX -- {} +
    fi
