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
	bash scripts/aoctl.sh util generate docs

tests:             ## the five TEST suites; catalog + mutants are opt-in
	bash scripts/aoctl.sh util test --skip mutation --skip catalog

unit-tests:        ## the #[cfg(test)] modules inside the crates
	bash scripts/aoctl.sh util test unit

integration-tests: ## tests/*.rs — each its own crate, public API only
	bash scripts/aoctl.sh util test integration

doc-tests:         ## the examples in the doc comments
	bash scripts/aoctl.sh util test doc

mutation-tests:    ## does a test actually ASSERT? (cargo-mutants; slow)
	bash scripts/aoctl.sh util test mutation

cli-tests:         ## the shell scenario suite (specs/test/cli/scenarios.tab)
	bash scripts/aoctl.sh util test cli

catalog:           ## what is testable here, and what tests it
	bash scripts/aoctl.sh util test catalog

gui-tests:         ## the GUI suite (gui/<app> workspaces)
	bash scripts/aoctl.sh util test gui

deploy:            ## deploy by the host method, into $$AO_HOME (default /usr/local)
	bash scripts/aoctl.sh util install host

undeploy:          ## remove the host deployment
	bash scripts/aoctl.sh util uninstall host

verify:            ## check the host install: present, current, unmodified
	bash scripts/aoctl.sh util verify host

examples:          ## run the shipped examples as smoke tests
	bash scripts/aoctl.sh util example

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --all-targets
