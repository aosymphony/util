# ao-util — developer entry points. See ../ao/LAYOUT-conventions.md.
# The four test kinds are separately callable; `make tests` runs them all.
# DEPLOY is the verb; host/docker/… are its methods.
.PHONY: help build tests unit-tests integration-tests doc-tests \
mutation-tests cli-tests catalog gui-tests deploy undeploy examples fmt \
        clippy

help:              ## list the targets
	@grep -hE '^[a-z][a-z0-9-]*:.*##' $(MAKEFILE_LIST) \
	  | sed -e 's/:[^#]*##/\t/' | sort | expand -t 20

build:             ## cargo build the workspace
	cargo build --workspace

tests:             ## the five TEST suites; catalog + mutants are opt-in
	bash tests/test.sh --skip mutants --skip catalog

unit-tests:        ## the #[cfg(test)] modules inside the crates
	bash tests/test.sh unit

integration-tests: ## tests/*.rs — each its own crate, public API only
	bash tests/test.sh integration

doc-tests:         ## the examples in the doc comments
	bash tests/test.sh doc

mutation-tests:    ## does a test actually ASSERT? (cargo-mutants; slow)
	bash tests/test.sh mutants

cli-tests:         ## the shell scenario suite (tests/cli/scenarios.tab)
	bash tests/test.sh cli

catalog:           ## what is testable here, and what tests it
	bash tests/test.sh catalog

gui-tests:         ## the GUI suite (tests/gui/run-all.sh)
	bash tests/test.sh gui

deploy:            ## deploy by the host method, into $$AO_HOME (default /usr/local)
	./deploy/deploy.sh install

undeploy:          ## remove the host deployment
	./deploy/deploy.sh uninstall

verify:            ## check the host install: present, current, unmodified
	./deploy/deploy.sh verify

examples:          ## run the shipped examples as smoke tests
	bash examples/run-all.sh

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --all-targets
