.PHONY: dev build apk test test-all test-core test-desktop test-migrate lint fmt clean install migrate extract-sr6-book check-sr6-book test-sr4-book test-sr6-book extract-texts test-book-text plugins test-plugins check-wasm chummer-data chummer6a-data game-data rebuild-game-data game-data-status copy-book-data test-browser help check-deps setup

DESKTOP_DIR = apps/desktop
GAME_DATA = game_data.db
REQUIRED_TOOLS = cargo rustc node npm

help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-17s\033[0m %s\n", $$1, $$2}'

check-deps: ## Verify required toolchains (cargo, rustc, node, npm) are installed
	@missing=""; \
	for tool in $(REQUIRED_TOOLS); do \
		if ! command -v $$tool >/dev/null 2>&1; then \
			missing="$$missing $$tool"; \
		fi; \
	done; \
	if [ -n "$$missing" ]; then \
		echo "Error: missing required tools:$$missing" >&2; \
		echo "" >&2; \
		echo "Run 'make setup' to install, or install manually:" >&2; \
		echo "  Rust (cargo, rustc): https://rustup.rs/" >&2; \
		echo "  Node.js (node, npm): https://nodejs.org/ (or use nvm/fnm)" >&2; \
		exit 1; \
	fi

setup: ## Install missing toolchains (Rust via rustup; Node instructions printed)
	@if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then \
		echo "Installing Rust via rustup..."; \
		curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable; \
		echo "Rust installed. Restart your shell or run: source \$$HOME/.cargo/env"; \
	else \
		echo "Rust already installed: $$(rustc --version)"; \
	fi
	@if ! command -v node >/dev/null 2>&1 || ! command -v npm >/dev/null 2>&1; then \
		echo ""; \
		echo "Node.js / npm is not installed. Install it via one of:"; \
		echo "  - nvm:   https://github.com/nvm-sh/nvm (recommended)"; \
		echo "  - fnm:   https://github.com/Schniz/fnm"; \
		echo "  - apt:   sudo apt-get install -y nodejs npm"; \
		echo "  - brew:  brew install node"; \
		exit 1; \
	else \
		echo "Node.js already installed: $$(node --version), npm $$(npm --version)"; \
	fi

install: check-deps ## Install all dependencies (Rust + Node)
	cd $(DESKTOP_DIR) && npm install

dev: check-deps ## Launch the desktop app in development mode
	cd $(DESKTOP_DIR) && npm run tauri dev

build: check-deps ## Build production desktop installers (AppImage, deb, dmg, msi)
	cd $(DESKTOP_DIR) && npm run tauri build

apk: ## Build the unsigned Android app for 64-bit ARM phones (needs JAVA_HOME, ANDROID_HOME, NDK_HOME)
	cd $(DESKTOP_DIR) && npm run tauri -- android build --apk --target aarch64 --ci

test: check-deps ## Run all Rust tests (excludes migration tests that need vendor/ data)
	cargo test

test-all: check-deps ## Run ALL tests including migration tests (requires vendor/ repos)
	cargo test -- --include-ignored

test-core: check-deps ## Run core crate tests only
	cargo test -p personafix-core

test-desktop: check-deps ## Run desktop IPC command tests only
	cargo test -p personafix-desktop

test-migrate: check-deps ## Run migration XML parser tests (requires vendor/ repos)
	cargo test -p personafix-migrate -- --ignored

plugins: check-deps ## Build the sample plugins (requires `rustup target add wasm32-unknown-unknown`)
	cd plugins/session-log && cargo build --release --target wasm32-unknown-unknown --target-dir ../../target/plugins
	cp target/plugins/wasm32-unknown-unknown/release/session_log.wasm plugins/session-log/module.wasm

test-plugins: plugins ## Test the sample plugins, also as built modules
	cd plugins/session-log && cargo test --target-dir ../../target/plugins
	cargo test -p personafix-desktop --features built-plugins the_built_sample

lint: check-deps ## Run clippy, TypeScript type checking and the check of translations
	cargo clippy -- -D warnings
	cd $(DESKTOP_DIR) && npx tsc --noEmit
	node tools/i18n/check.mjs
	node --test 'tools/i18n/*.test.mjs' 'apps/desktop/test/*.test.mjs'

fmt: check-deps ## Format all Rust and check formatting
	cargo fmt --all

fmt-check: check-deps ## Check formatting without modifying files
	cargo fmt --all --check

extract-sr6-book: ## Read SR6 data from your own PDFs in vendor/6e-books/ into vendor/sr6-book/ (requires poppler)
	python3 -I tools/sr6_book/extract.py --books vendor/6e-books --out vendor/sr6-book

check-sr6-book: ## Compare the extracted SR6 data with other sources and list what couldn't be read
	python3 -I tools/sr6_book/check.py --books vendor/6e-books --data vendor/sr6-book --vendor vendor

extract-texts: ## Read what your own PDFs say about each thing into vendor/book-text/ (requires poppler and game_data.db)
	python3 -I tools/book_text/extract.py --books SR4=vendor/4e-books --books SR5=vendor/5e-books --books SR6=vendor/6e-books

test-book-text: ## Test the reader of texts (invented texts, no PDFs needed)
	python3 -I tools/book_text/test_book_text.py

check-wasm: check-deps ## Build the rules engine for WASM (requires `rustup target add wasm32-unknown-unknown`)
	cargo build -p personafix-core --target wasm32-unknown-unknown

test-sr4-book: ## Test the corrections of the SR4 data (requires vendor/sr4-book and game_data.db)
	cargo test -p personafix-data --test sr4_corrections -- --include-ignored

test-sr6-book: ## Test the SR6 book extractor (invented entries, no PDFs needed)
	python3 -I tools/sr6_book/test_sr6_book.py

chummer-data: ## Fetch the parts of Chummer that the game data is made from into vendor/
	bash tools/chummer_data.sh vendor

chummer6e-data: ## Fetch Chummer's SR6 fork into vendor/, only for make check-sr6-book to compare with
	bash tools/chummer_data.sh vendor 6e

test-browser: check-deps ## Drive the real app in Chrome (requires game_data.db; E2E_PUBLIC=1 leaves out what needs the books)
	cargo test -p personafix-desktop --test e2e -- --include-ignored --nocapture

game-data: check-deps ## Make game_data.db from scratch: fetch Chummer, read the SR6 PDFs if needed, migrate (docs/setup.md)
	@MAKE="$(MAKE)" bash tools/game_data.sh build

rebuild-game-data: check-deps ## Make game_data.db anew from what is in vendor/, replacing the old one if all goes well
	@MAKE="$(MAKE)" bash tools/game_data.sh rebuild

game-data-status: ## Show which sources of game_data.db are there and which are missing
	@bash tools/game_data.sh status

copy-book-data: ## Copy the private book data from another checkout: make copy-book-data FROM=host:Projects/personafix
	@bash tools/game_data.sh copy "$(FROM)"

migrate: check-deps ## Only the last step of game-data: write vendor/ data into game_data.db, on top of what it has
	cargo run --bin personafix-migrate -- \
		--sr5-path vendor/chummer5a/Chummer/data \
		--sr5-corrections vendor/sr5-book/corrections \
		--sr4-path vendor/ChummerGenSR4/bin/data \
		--sr4-corrections vendor/sr4-book/corrections \
		--sr6-book-path vendor/sr6-book \
		--output $(GAME_DATA)

clean: ## Clean all build artifacts
	cargo clean
	rm -rf $(DESKTOP_DIR)/dist $(DESKTOP_DIR)/node_modules
