# Mail integration tests

Use these checks for the Rust plugin, terminal and service. PsiDE’s **Tests** view runs the UI suites independently.

## Prerequisites

Install Python 3.12 or later, Git and Rust 1.100.0. Use a Psibase Git checkout containing `dcea9c728f779e3fd1c2b515b4c639d3470f5dba` and a PSIO checkout containing `c9504032f069cdb49c6d6b7f6cf6a7add4a0413d`. The harness locates PSIO at `$PSIBASE/external/psio` by default. Set `--psio` to choose another checkout.

The harness exports both revisions into a temporary directory and replaces the Rust unit sources, integration suites and schemas with this project’s files. Cargo uses the platform’s pinned dependency graph. A first run may need network access to fetch crates. Set `CARGO_TARGET_DIR` outside this repository to keep a compilation cache.

## Native client tests

From the root of the Mail project, point `PSIBASE` at your SDK checkout and run

```sh
python3 native/test.py --psibase "$PSIBASE"
```

The [history tests](../rust/mail-client-plugin/tests/history.rs) exercise the real fetch and cryptographic operations against in-memory Files and disposable Vault keys. The harness passes the [multi-device scenario](../tests/devices.users.json) to this suite. It verifies the encrypted fixture, matching outbox digest and exact scoped Vault responses, offline opening, key substitution, tampering, wrong-account reads, locked Vault, warm invalidation and independent markers. The fixture contains only disposable test data. Never use a personal key or letter for a device scenario.

The [badge tests](../rust/mail-client-plugin/tests/badge.rs) exercise the real plugin with simulated host calls. They check account isolation, unread counts, notification ordering, duplicate IDs, first-seen times, cache reuse and recovery from a locked Vault.

The native suites cover sending, replies, permissions, malformed input, readable and hashed account names, file handling and CLI navigation. One upstream case about addressing a recipient by account number remains marked ignored while KeyRoots requires an account name.

The [outbox tests](../rust/mail-client-plugin/tests/outbox.rs) simulate a second device committing while a send is in progress. They run the real Mail plugin and sealing code against an in-memory Files implementation. They cover creation and append races, replay, repeated conflicts, unreadable files and write failures.

## Service tests

Install the corresponding Psibase tools and the Rust Wasm target used by your SDK. Run the notice and query tests on an isolated psitest chain.

```sh
python3 native/test.py --psibase "$PSIBASE" --chain \
  --cargo-psibase "$PSIBASE/build/bin/cargo-psibase" \
  --psitest "$PSIBASE/build/bin/psitest-rs"
```

This exercises notice creation, coalescing, clearing, paging and access rules. The test chain does not exercise the site.

## Live Home scenario

The optional `--home HTTPS_PORT` mode stages `tonight.mjs` alongside the platform’s Playwright helpers. It creates three accounts per viewport and sends real letters on the selected network. Use only a disposable test chain with Mail and the signup, Home and App Store services installed. The script header documents `PSIBASE_HOST`, `PSIBASE_CA`, `PLAYWRIGHT_CORE`, browser and viewport settings. It requires Node.js and the matching Playwright browser installation. The app running on that chain must be deployed separately.
