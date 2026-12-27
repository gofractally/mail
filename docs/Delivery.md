# Mail delivery and storage

A letter stays in the sender’s Files. Mail adds a notice so the recipient knows whose files to check. Opening a letter records a read mark on that device. It sends no receipt to the writer.

## Where the data lives

| Record | Location | Visibility |
| --- | --- | --- |
| Two sealed copies of a letter | Sender’s Files under `apps/mail/to/<recipient>` | Each party opens its own copy with its Vault key. The file name, size and changes are visible to node operators. |
| Notice for the sender and recipient | Mail service | Both accounts can query the pair. Anyone with the underlying chain state can inspect it. |
| Read IDs | Plugin table `Read` | Local to the signed-in account on that device. |

The [client API](../rust/mail-client-api/src/lib.rs) defines the PSSZ records. A `Letter` contains a random 16-byte ID, the two account names, subject, plain text, sender timestamp and an optional reply ID. The sender seals the packed letter twice. The resulting `Sealed` record holds `to_box` and `own_box`. An `Outbox` stores these pairs oldest first.

Each box consists of a 33-byte ephemeral public key and the authenticated ciphertext produced by `psibase_app_keys::seal_to`. The key scope binds the box to the chain, receiving account and Mail. The recipient’s first-contact child uses `mail.letter/1`. The sender’s own key named `enc` uses `mail.own-copy/1`. KeyRoots can supply the recipient’s public key before they first open Mail. A missing or changed key stops the send.

## How a letter reaches the inbox

1. The plugin checks the originating view and the signed-in account. Only Mail’s own page and terminal view can read or send. Home supplies the session. Opening the site at the top level hands control to Home.
2. After validating the draft and sealing both copies, the sender checks for an existing notice. If needed, `mail.notify` creates the pair. The notice points to a known path and contains no content ID or message count.
3. Files checks permission and quota. The first use may require a grant. Mail reads the current outbox and its content ID together, then submits the updated bytes with that ID. Creation requires an absent file. On a version conflict Mail rereads and retries the same sealed pair, up to three writes. Seeing the exact pair already present ends the operation successfully.
4. The recipient checks for senders through `r-mail` and reads each sender’s outbox for this account through `app_read_of`. The Vault handles key operations in batches. Mail checks that each opened letter names the same sender and recipient as its location. An unreadable or mismatched copy increments the unopened count.
5. Sent opens the writer’s own copies from the same files. Reply sets the original ID in the new letter. Opening a letter leaves the notice intact.

Account comparisons use numeric identity. A file’s name uses the canonical text of the recipient’s number, such as `bob` or a leading `#` and thirteen characters for a hashed name. Files escapes the name when constructing a URL. KeyRoots still requires a name for recipient lookup. The [account tests](../rust/mail-client-plugin/tests/hashed.rs) track that limitation.

## Delivery limits

The notice and file commit are separate transactions. A failed first write can leave a notice with an empty inbox. A timeout leaves delivery uncertain. Check Sent before issuing a new send, which creates a fresh ID. An older client using unconditional writes can still overwrite another device’s work.

Mail reads and rewrites the whole outbox. Past 1,000,000 packed bytes the oldest letters fall out of the file. They then disappear from both parties’ future reads. The recipient has no independent retained copy. Inbox refresh uses polling. Mail currently uses chain-backed Files and its own notices. Peer delivery, provider storage and Home coordination through the shared Mailbox service remain future work.

## Packaging and checks

The `mail` account serves its Files site through `r-mail`. The network package requests App Store listing during post-install and post-boot. See the [API guide](API.md) for calls and limits and the [integration guide](../native/README.md) for plugin, terminal, service and Home checks.
