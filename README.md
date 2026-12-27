# Mail

Read, write and reply to letters between accounts in Home. A sender’s Files hold two sealed copies, one for each account. The Mail service keeps one notice per sender and recipient. It tells the inbox where to look. A node operator can see the account pair and file metadata. Supervisor syncs encrypted fetched mail and read markers between devices signed in to the same account on the same network. Home can stay open with Mail closed on both devices. Both devices must be reachable with Vault unlocked.

The [delivery and storage guide](docs/Delivery.md) describes what each participant can read, how Mail identifies senders, and what happens when devices write concurrently.

## Work in PsiDE

1. Open this repository as a project with the PsiDE system SDK. Choose **Build** to compile the service, query service, client plugin, terminal view and React page from this checkout.
2. Open **Tests**. The browser suites use the DOM and an in-memory plugin. Choose `tests/devices.users.json` for a second test using the compiled Mail plugin, separate device stores and a disposable test chain. Neither needs a personal account.
3. For the live app, deploy the network package to your development chain and open Mail inside **Home**. Sign in with an account that can use Files and has a key registered in KeyRoots. Opening Mail directly hands the tab back to Home.

For the same device test from a terminal with the multi-device PsiDE SDK, run

```sh
clpsi pside test . --sdk "$PSIDE_SDK" --suite tests/devices.users.json --browser chromium
clpsi pside test . --sdk "$PSIDE_SDK" --suite tests/devices.users.json --browser webkit
```

The test starts with a verified encrypted letter on Alice’s Mac. The [native test](rust/mail-client-plugin/tests/history.rs) checks that fixture against a real Mail fetch using disposable test keys and simulated Files. The browser test closes Mail on the Mac and syncs over WebRTC while both Mail plugins are unloaded. Alice opens the letter on her phone. The Mac receives one change event and shows the updated badge. Carol gets zero introductions or sync messages and opens an empty inbox.

The browser suites exercise the inbox, links to individual letters, composing, replies, pending sends, error handling, read state, polling, account formatting, field limits, date rendering, page entry and styles. The Rust tests cover actual sealing and opening, the plugin, CLI and notice service. See [additional tests](native/README.md).

## Unread mail in Home

Home can display the unread count and up to eight notices with the sender and subject. Opening one goes to `/l/<letter-id>` and records a read marker for the account. If the letter is missing or belongs to another account, Mail shows the inbox. The link is handled once so you can go back to the list.

Mail updates the badge when it reads the inbox or marks a letter read. It uses the last successful inbox read for the active account. New mail can take until the next inbox check to appear.

## Project layout

| Area | Sources |
| --- | --- |
| Notice actions and signed-in queries | `rust/mail`, `rust/r-mail` |
| Typed client API, plugin and terminal | `rust/mail-client-api`, `rust/mail-client-plugin`, `rust/mail-cli-view` |
| Page and startup assets | `ui/src`, `ui/common`, `site` |
| Browser test entry | `tests/pside.json`, `tests/web.ts` |
| App Store listing | `profile.json`, `appstore` |

## Dependencies

`pside.json` declares the build units and their dependency order. `pside.lock` pins the compiler kit. Use PsiDE’s **Dependencies** view for the network interfaces under `deps/` and their hashes in `dependencies.lock`. Review any schema changes before refreshing pins. `network.json` lists installation prerequisites. The client asks Files to store and retrieve letters and KeyRoots to look up the recipient’s key. The service checks recipients with Accounts.

This repository owns the app, its documentation and its tests. In a Psibase checkout, the compatibility package at `packages/user/Mail` links to these sources under `app/`. Make changes here, verify them, then update the pinned revision in Psibase. The Cargo and Vite wrappers in Psibase only adapt the layout to its workspace.

The initial sources come from [Psibase Mail](https://github.com/gofractally/psibase/tree/dcea9c728f779e3fd1c2b515b4c639d3470f5dba/packages/user/Mail). The checkout also includes that revision’s `psibase_app_keys` library, KeyRoots, Ipfs and XFiles client APIs and CommonApi’s field and preference helpers. The preference bootstrap in `site/preferences.js` runs before the first render. React and the Home client library come from the locked SDK. The query schema in `rust/r-mail/query.graphql` is the Mail package’s schema.

Mail currently sends to a single account by name. It has no attachment picker or draft synchronization. The inbox checks Files periodically. The page does not clear the notice when a letter is opened.

## TypeScript and API checks

Read the [Mail API guide](docs/API.md) for the client calls, transaction permissions, notice queries and storage limits.

The optional command-line check uses Node.js 22 or newer and the same strict compiler and declarations as PsiDE. Set `PSIDE_SDK` to the directory containing `pside.mjs` and `typecheck.mjs`. A standalone checkout can use the SDK installed with PsiDE. No npm install is required.

```sh
node tools/check.mjs "$PSIDE_SDK"
```

This checks the React entry, page, plugin signatures, shared helpers and browser tests. The test declaration for `?raw` describes the source strings supplied by PsiDE.

To verify the documentation too, point the second argument at a Mail build directory containing `schema/mail.json` and `schema/mail-rpc.json`.

```sh
node tools/check.mjs "$PSIDE_SDK" ../mail-release
```

This generates the API metadata in memory, checks all action parameters and named types and validates each document against the exact schema bytes. The annotation sources under `docs/` are separate from the compiled Rust units.
