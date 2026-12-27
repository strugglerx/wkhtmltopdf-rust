.DEFAULT_GOAL := help

BIN := wkrs
RELEASE_BIN := target/release/$(BIN)
DEMO_COVER := examples/cover.html
DEMO_BACK_COVER := examples/back_cover.html
DEMO_HEADER := examples/header.html
DEMO_FOOTER := examples/footer.html
DEMO_HTML := examples/demo.html
DEMO_PDF := examples/demo.pdf

.PHONY: help build release demo demo-image demo-receipt demo-safety demo-ack demo-poster stress bench wasm-check wasm-build wasm-demo serve check test fmt lint size install clean

help: ## Show this help message
	@awk 'BEGIN {FS = ":.*##"; printf "Usage:\n  make \033[36m<target>\033[0m\n\nTargets:\n"} /^[a-zA-Z0-9_-]+:.*##/ {printf "  \033[36m%-11s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build debug binary (wkrs)
	cargo build --bin $(BIN)

release: ## Build optimized release binary (wkrs)
	cargo build --release --bin $(BIN)

demo: ## Render showcase PDF (cover + TOC + header/footer + back cover)
	cargo run --bin $(BIN) -- --cover $(DEMO_COVER) --back-cover $(DEMO_BACK_COVER) --toc --header-html $(DEMO_HEADER) --footer-html $(DEMO_FOOTER) --margin-top 22 --margin-bottom 20 $(DEMO_HTML) $(DEMO_PDF)

demo-image: release ## Render showcase PNG long-image & cover preview
	./$(RELEASE_BIN) --long-image --dpi 144 examples/report_images.html examples/report_images.png
	./$(RELEASE_BIN) --page 1 --dpi 144 --cover $(DEMO_COVER) $(DEMO_HTML) examples/demo_p1.png

demo-receipt: release ## Render 80mm POS thermal receipt PNG at 203 DPI
	./$(RELEASE_BIN) --page-size 80mm --margin-top 4 --margin-right 4 --margin-bottom 4 --margin-left 4 --long-image --dpi 203 examples/receipt_80mm.html examples/receipt_80mm.png

demo-safety: release ## Render Word-style mixed-orientation safety inspection report PDF
	./$(RELEASE_BIN) --cover examples/safety_cover.html --toc --toc-header-footer --header-html examples/safety_header.html --footer-html examples/safety_footer.html --margin-top 22 --margin-bottom 20 --page-offset 2 examples/safety_report.html examples/safety_inspection_demo.pdf

demo-ack: release ## Render electronic filing receipt with official red stamp
	./$(RELEASE_BIN) --stamp examples/assets/official_seal.png --stamp-pages 1 --stamp-width 38 --stamp-right 28 --stamp-bottom 44 examples/receipt_ack.html examples/receipt_ack.pdf

demo-poster: release ## Render 120x210mm marketing promo poster long-image JPEG
	./$(RELEASE_BIN) --page-width 120 --page-height 210 --margin-top 0 --margin-right 0 --margin-bottom 0 --margin-left 0 --long-image --format jpeg --dpi 120 --quality 88 examples/poster_promo.html examples/poster_promo.jpg

stress: release ## Render all 4 real-world stress & enterprise reports
	./$(RELEASE_BIN) --margin-top 18 --margin-bottom 18 --header-left "wkrs 图文与 Grid 报告" --header-right "{{section}}" --header-line --footer-left "wkrs Image Suite" --footer-right "第 {{page}} 页 / 共 {{total_pages}} 页" --footer-line examples/report_images.html examples/report_images.pdf
	./$(RELEASE_BIN) --orientation landscape --margin-top 20 --margin-bottom 18 --header-left "2026 年度财务预算与审计明细" --header-right "Landscape A4" --header-line --footer-left "财务合规审计部 · 机密" --footer-right "第 {{page}} 页 / 共 {{total_pages}} 页" --footer-line examples/report_financial_landscape.html examples/report_financial_landscape.pdf
	./$(RELEASE_BIN) --cover $(DEMO_COVER) --back-cover $(DEMO_BACK_COVER) --toc --header-html $(DEMO_HEADER) --footer-html $(DEMO_FOOTER) --margin-top 22 --margin-bottom 20 examples/report_stress.html examples/report_stress.pdf
	./$(RELEASE_BIN) --toc --header-html $(DEMO_HEADER) --footer-html $(DEMO_FOOTER) --margin-top 22 --margin-bottom 20 --watermark "星辰架构 · 机密评审版" --stamp examples/assets/official_seal.png --stamp-pages last --stamp-width 42 --stamp-right 34 --stamp-bottom 88 --paging-seal examples/assets/official_seal.png --paging-seal-width 42 --paging-seal-y 0.5 examples/report_enterprise_mixed.html examples/report_enterprise_mixed.pdf

bench: release ## Run reproducible CLI + HTTP benchmark suite
	./scripts/bench.sh

wasm-check: ## Type-check wkrs-wasm for wasm32-unknown-unknown
	cargo check --target wasm32-unknown-unknown -p wkrs-wasm

wasm-build: ## Build size-optimized WASM package (crates/wkrs-wasm/pkg/)
	wasm-pack build crates/wkrs-wasm --target web --profile wasm-release

wasm-demo: ## Build WASM if needed and serve repo root on :8080 for browser demo
	@if [ ! -f crates/wkrs-wasm/pkg/wkrs_wasm.js ]; then $(MAKE) wasm-build; fi
	@echo "Open http://localhost:8080/examples/wasm-demo/"
	python3 -m http.server 8080

serve: ## Start local HTTP rendering server (--serve)
	cargo run --bin $(BIN) -- --serve

check: ## Type-check all targets
	cargo check --all-targets

test: ## Run test suite
	cargo test

fmt: ## Format Rust source files
	cargo fmt

lint: ## Run clippy on all targets
	cargo clippy --all-targets

size: ## Show release binary size (target/release/wkrs)
	@if [ ! -f "$(RELEASE_BIN)" ]; then \
		echo "Release binary not found at $(RELEASE_BIN). Run 'make release' first." >&2; \
		exit 1; \
	fi
	@ls -lh "$(RELEASE_BIN)" | awk '{printf "%s  %s\n", $$5, $$9}'

install: ## Install wkrs binary to Cargo bin directory
	cargo install --path crates/wkrs-cli --bin $(BIN) --force

clean: ## Remove build artifacts
	cargo clean
