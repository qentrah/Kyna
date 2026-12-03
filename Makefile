PREFIX ?= $(HOME)/.local
VSCODE ?= code
VSCODE_EXTENSION_VERSION := $(shell sed -n 's/.*"version": "\([^"]*\)".*/\1/p' editors/vscode-kyna/package.json | head -1)

.PHONY: all build release test format lint install install-all run cli-screenshot vscode-package vscode-install clean
all: build

build:
	cargo build --locked -p ky

release:
	cargo build --locked --release -p ky

test:
	cargo test --locked --workspace

format:
	cargo fmt --all

lint:
	cargo clippy --locked --workspace --all-targets -- -D warnings

install:
	cargo install --locked --path crates/ky --root "$(PREFIX)"

run:
	cargo run --locked -p ky -- run "$(FILE)"

cli-screenshot: build
	python3 tools/render-cli-screenshot.py

vscode-package:
	sh tools/package-vscode.sh

vscode-install: vscode-package
	"$(VSCODE)" --install-extension editors/vscode-kyna/kyna-language-support-$(VSCODE_EXTENSION_VERSION).vsix --force

install-all: install vscode-install

clean:
	cargo clean
