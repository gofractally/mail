# Mail delivery and storage

A letter stays in the sender’s Files. Mail adds a notice so the recipient knows whose files to check. Opening a letter records a read mark for the recipient’s account. It sends no receipt to the writer.

## Where the data lives

| Record | Location | Visibility |
| --- | --- | --- |
| Two sealed copies of a letter | Sender’s Files under `apps/mail/to/<recipient>` | Each party opens its own copy with its Vault key. The file name, size and changes are visible to node operators. |
| Notice for the sender and recipient | Mail service | Both accounts can query the pair. Anyone with the underlying chain state can inspect it. |
| Fetched letter | `shared/v1/CachedLetter` | One authenticated encrypted row per sender, recipient and ID. Only the recipient’s Mail scope opens it. |
| Read marker | `shared/v1/ReadState` | One digest per opened ID, shared within the recipient’s account. |
| First-seen time | `FirstSeen` | Device-local. Used to cap future sender timestamps for sorting and notices. |

The [client API](../rust/mail-client-api/src/lib.rs) defines the PSSZ records. A `Letter` contains a random 16-byte ID, the two account names, subject, plain text, sender timestamp and an optional reply ID. The sender seals the packed letter twice. The resulting `Sealed` record holds `to_box` and `own_box`. An `Outbox` stores these pairs oldest first.

Each box consists of a 33-byte ephemeral public key and the authenticated ciphertext produced by `psibase_app_keys::seal_to`. The key scope binds the box to the chain, receiving account and Mail. The recipient’s first-contact child uses `mail.letter/1`. The sender’s own key named `enc` uses `mail.own-copy/1`. KeyRoots can supply the recipient’s public key before they first open Mail. A missing or changed key stops the send.

## How a letter reaches the inbox

1. The plugin checks the originating view and the signed-in account. Only Mail’s own page and terminal view can read or send. Home supplies the session. Opening the site at the top level hands control to Home.
2. After validating the draft and sealing both copies, the sender checks for an existing notice. If needed, `mail.notify` creates the pair. The notice points to a known path and contains no content ID or message count.
3. Files checks permission and quota. The first use may require a grant. Mail reads the current outbox and its content ID together, then submits the updated bytes with that ID. Creation requires an absent file. On a version conflict Mail rereads and retries the same sealed pair, up to three writes. Seeing the exact pair already present ends the operation successfully.
4. The recipient checks for senders through `r-mail` and reads each sender’s outbox for this account through `app_read_of`. The Vault handles key operations in batches. Mail checks that each opened letter names the same sender and recipient as its location. An unreadable or mismatched copy increments the unopened count.
5. Sent opens the writer’s own copies from the same files. Reply sets the original ID in the new letter. Opening a letter leaves the notice intact.

Account comparisons use numeric identity. A file’s name uses the canonical text of the recipient’s number, such as `bob` or a leading `#` and thirteen characters for a hashed name. Files escapes the name when constructing a URL. KeyRoots still requires a name for recipient lookup. The [account tests](../rust/mail-client-plugin/tests/hashed.rs) track that limitation.

## Shared history

The sender’s file path establishes the author. Anyone can encrypt to the published first-contact key. Mail therefore checks the file owner and recipient before creating a cache record. The encrypted PSSZ record binds the owner’s account number, the hash of the original recipient box and the opened letter. Only identical boxes from the same sender skip repeated first-contact opening.

For each new cache record, Mail asks Vault for the public point of its own `fetched` extension, then uses that point with the same private extension through `app_decap`. The operation stays scoped to the network, account and app. The context combines `mail.fetched/1`, the 32-byte row ID and a fresh 32-byte random nonce. The resulting per-record secret protects exactly one `psibase_app_keys::box_seal` ciphertext. Opening uses the same local Vault point and verifies the authentication tag, owner, recipient, sizes and row key. No sender-provided point or key in replicated storage supplies the authority. The shared tables expose row counts, opaque IDs and ciphertext sizes.

Supervisor copies rows over its authenticated same-account link while Home is open. This works after the first fetch, including after a sender trims their outbox. Both devices need to be reachable together. A disconnected device catches up on reconnect. Clearing the last local copy before it has synced loses that copy. The read markers and fetched letters remain until local storage is cleared. The app has no shared deletion or automatic retention setting yet.

The active Mail page uses a payload-free `inbox_changed` notification to reload local history. It can also open fetched letters when a Files refresh fails, provided Vault is available. Downloads of new letters from Files still require a refresh. Sent continues to open the sender’s own Files copies.

## Local read costs

`cached_inbox` needs the local tables and an unlocked Vault. It performs no notice query, transaction, key-directory lookup or Files call. A read uses pages of 32 records and asks Vault for one scoped secret per encrypted record in bounded batches. It also reads the marker pages. The plugin still decrypts and materializes the entire inbox for the existing view API. A change notification refreshes this local snapshot. Large inboxes will benefit from a paginated view and a separate summary index. The local first-seen ordering step indexes timestamps by sender and ID to avoid a linear scan for each letter.

On a network refresh the plugin also checks notices and downloads sender outboxes. A previously verified box from the same source needs no new first-contact opening. Each new letter requires a first-contact opening and one secret for its cache record. Reopening an unchanged inbox writes no shared rows.

## Delivery limits

The notice and file commit are separate transactions. A failed first write can leave a notice with an empty inbox. A timeout leaves delivery uncertain. Check Sent before issuing a new send, which creates a fresh ID. An older client using unconditional writes can still overwrite another device’s work.

Mail reads and rewrites the whole outbox. Past 1,000,000 packed bytes the oldest letters fall out of the file. The sender loses those entries from Sent. Recipients retain letters they already fetched. Inbox refresh uses polling. Mail currently uses chain-backed Files and its own notices. Peer delivery, provider storage and Home coordination through the shared Mailbox service remain future work.

## Packaging and checks

The `mail` account serves its Files site through `r-mail`. The network package requests App Store listing during post-install and post-boot. See the [API guide](API.md) for calls and limits and the [integration guide](../native/README.md) for plugin, terminal, service and Home checks.
