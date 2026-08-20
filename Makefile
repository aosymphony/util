# ao-util — developer entry points. See ../ao/LAYOUT-conventions.md.
# The four test kinds are separately callable; `make tests` runs them all.
# DEPLOY is the verb; host/docker/… are its methods.
.PHONY: help build tests unit-tests integration-tests doc-tests \
mutation-tests cli-tests catalog gui-tests deploy undeploy examples fmt \
        clippy docs

help:              ## list the targets
	@grep -hE '^[a-z][a-z0-9-]*:.*##' $(MAKEFILE_LIST) \
	  | sed -e 's/:[^#]*##/\t/' | sort | expand -t 20

build:             ## cargo build the workspace
	cargo build --workspace

docs:         ## build the API docs into target/doc
	./scripts/deploy.sh generate docs

tests:             ## the five TEST suites; catalog + mutants are opt-in
	bash scripts/test.sh --skip mutants --skip catalog

unit-tests:        ## the #[cfg(test)] modules inside the crates
	bash scripts/test.sh unit

integration-tests: ## tests/*.rs — each its own crate, public API only
	bash scripts/test.sh integration

doc-tests:         ## the examples in the doc comments
	bash scripts/test.sh doc

mutation-tests:    ## does a test actually ASSERT? (cargo-mutants; slow)
	bash scripts/test.sh mutants

cli-tests:         ## the shell scenario suite (specs/test/cli/scenarios.tab)
	bash scripts/test.sh cli

catalog:           ## what is testable here, and what tests it
	bash scripts/test.sh catalog

gui-tests:         ## the GUI suite (specs/test/gui/run-all.sh)
	bash scripts/test.sh gui

deploy:            ## deploy by the host method, into $$AO_HOME (default /usr/local)
	./scripts/deploy.sh install host

undeploy:          ## remove the host deployment
	./scripts/deploy.sh uninstall host

verify:            ## check the host install: present, current, unmodified
	./scripts/deploy.sh verify host

examples:          ## run the shipped examples as smoke tests
	bash examples/run-all.sh

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --all-targets
