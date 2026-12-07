
SHELL := /bin/sh
.DEFAULT_GOAL := help

NPM ?= npm
CARGO ?= cargo
PYTHON ?= python3

# Python tools
ARCHIVER_DIR := tools/mosaic-archiver-tui
STRESS_DIR := tools/mosaic-stress-cli

ARCHIVER_PYTHON := $(ARCHIVER_DIR)/.venv/bin/python
STRESS_PYTHON := $(STRESS_DIR)/.venv/bin/python

.PHONY: help setup install install-npm npm-ci npm-install install-tools \
	install-archiver install-archiver-editable install-stress \
	dev dev-web build build-web build-app build-all preview typecheck \
	rust-check rust-fmt-check rust-test rust-clippy \
	test-python test-archiver test-stress test check \
	archiver-help stress-help

# General
help: ## List available commands
	@awk 'BEGIN {FS = ":.*##"} /^[a-zA-Z0-9_-]+:.*##/ {printf "  %-28s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: install-npm install-tools ## Install npm dependencies and configure Python tools

install: setup ## Alias for setup

# npm
install-npm: npm-ci ## Install npm dependencies using package-lock.json

npm-ci: ## Install npm dependencies reproducibly (npm ci)
	$(NPM) ci

npm-install: ## Install or update npm dependencies (npm install)
	$(NPM) install

# Python tools
install-tools: install-archiver-editable install-stress ## Install both Python tools in editable mode

install-archiver: $(ARCHIVER_PYTHON) ## Install the archiver package
	cd "$(ARCHIVER_DIR)" && "$(ARCHIVER_PYTHON)" -m pip install .

install-archiver-editable: $(ARCHIVER_PYTHON) ## Install the archiver in editable mode
	cd "$(ARCHIVER_DIR)" && "$(ARCHIVER_PYTHON)" -m pip install -e .

install-stress: $(STRESS_PYTHON) ## Install the stress CLI in editable mode
	cd "$(STRESS_DIR)" && "$(STRESS_PYTHON)" -m pip install -e .

$(ARCHIVER_PYTHON):
	cd "$(ARCHIVER_DIR)" && $(PYTHON) -m venv .venv

$(STRESS_PYTHON):
	cd "$(STRESS_DIR)" && $(PYTHON) -m venv .venv

# Development
dev: ## Start the Tauri desktop application in development mode
	$(NPM) run tauri dev

dev-web: ## Start only the Vite development server
	$(NPM) run dev

# Build
build: build-web ## Alias for build-web

build-web: ## Build the frontend
	$(NPM) run build

build-app: ## Build the desktop application with Tauri
	$(NPM) run tauri build

build-all: build-app ## Alias for build-app

preview: ## Serve the production frontend build locally
	$(NPM) run preview

typecheck: ## Run the frontend TypeScript typecheck
	$(NPM) run typecheck

# Rust
rust-check: ## Check the Rust backend
	$(CARGO) check --manifest-path src-tauri/Cargo.toml

rust-fmt-check: ## Check Rust formatting
	$(CARGO) fmt --manifest-path src-tauri/Cargo.toml --all -- --check

rust-test: ## Run Rust backend tests
	$(CARGO) test --manifest-path src-tauri/Cargo.toml

rust-clippy: ## Run Clippy on all Rust targets and features
	$(CARGO) clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features

# Python tests
test-python: test-archiver test-stress ## Run tests for both Python tools

test-archiver: install-archiver-editable ## Test the archiver tool
	cd "$(ARCHIVER_DIR)" && "$(ARCHIVER_PYTHON)" -m unittest discover -s tests -v

test-stress: install-stress ## Test the stress CLI
	cd "$(STRESS_DIR)" && "$(STRESS_PYTHON)" -m unittest discover -s tests -v

# Tests and validation
test: rust-test test-python ## Run Rust and Python tests

check: typecheck rust-fmt-check rust-clippy test ## Run frontend, Rust, and Python validation

# Tool help
archiver-help: install-archiver-editable ## Show archiver tool help
	"$(ARCHIVER_PYTHON)" -m archiver --help

stress-help: install-stress ## Show stress CLI help
	"$(STRESS_PYTHON)" -m mosaic_stress --help
