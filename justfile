# Every developer and CI command (ARCH 15). Install just: https://github.com/casey/just
# On Windows run from Git Bash. Web targets need pnpm (see docs/STATUS.md).

set windows-shell := ["bash", "-cu"]

default:
    @just --list

# host plus every module from local packs, unsigned, on 127.0.0.1:8484
dev:
    cargo xtask dev

fmt:
    cargo fmt --all

lint:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo xtask boundaries
    cargo xtask errors check

test:
    cargo test --workspace

# one module's tests
test-mod id:
    cargo test -p pf-mod-{{id}}

# regenerate TypeScript types (cargo xtask gen-types is not built yet: task P0.14)
gen:
    @echo "gen-types: nothing to do yet (task P0.14)"

check-gen: gen
    git diff --exit-code -- web/shell/src/lib/api/generated modules/*/web/src/generated

pack id="":
    cargo xtask pack {{id}}

# the host binary must contain no module (ARCH 15)
isolation:
    cargo xtask boundaries
    cargo build -p pf-host

new-module id:
    cargo xtask new-module {{id}}

errors-docs:
    cargo xtask errors docs

brand-check:
    cargo xtask brand-check

# web (needs pnpm and registry access; unverified, see docs/DECISIONS.md L16)
web-install:
    cd web && pnpm install

web-test:
    cd web && pnpm -r test

web-build:
    cd web && pnpm -r build

# the gate before every commit (README rule 3). Web steps join once the web builds.
verify:
    cargo fmt --all -- --check
    just lint
    just test
