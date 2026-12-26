BINARY := monobox
INSTALL_DIR := $(HOME)/.local/bin

.PHONY: all build release install-local test lint fmt fmt-check clean

all: build

build:
	cargo build --release

release: build

install-local: build
	rm -f $(INSTALL_DIR)/$(BINARY) $(HOME)/.cargo/bin/$(BINARY) $(HOME)/bin/$(BINARY) $(HOME)/go/bin/$(BINARY)
	mkdir -p $(INSTALL_DIR)
	cp target/release/$(BINARY) $(INSTALL_DIR)/$(BINARY)

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clean:
	cargo clean
