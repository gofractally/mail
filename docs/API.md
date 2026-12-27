# Mail API

Use the client plugin to read and send letters. Use the service only to record that an account has letters for another account. A notice does not say how many letters arrived, what they say or whether they were read.

## Client plugin

Mail’s web and terminal views talk to `/client/client-plugin.wasm` through Supervisor. The plugin checks both the originating application and the calling view. Calls from a different app or another plugin are refused. Reading or sending letters and marking them read require sign-in. The host calls `login(user, service, chain)` during setup. Switching accounts drops the previous account’s cached inbox.

The [TypeScript signatures](../ui/src/plugin.ts) cover the calls and fields the page uses. See the [Rust plugin interface](../rust/mail-client-api/src/lib.rs) for the complete schema, including Home’s badge and the `badge_changed` event. The page uses `inbox` to check Files and `cached_inbox` after a local sync notification or a failed refresh.

| Call | Result | Effect |
| --- | --- | --- |
| `inbox({})` | `{ letters: Message[], unopened: number }` | Reads up to ten notice pages, opens recipients’ copies and orders messages newest first. A malformed outbox or a letter that cannot be opened or matched to the sender and recipient increases `unopened`. |
| `cached_inbox({})` | `{ letters: Message[], unopened: number }` | Opens verified fetched history locally with Vault. Skips damaged or unauthenticated cache rows. The unopened count tracks Files failures and is zero for this call. |
| `shared_changed({table, keys})` | `null` | Supervisor invalidates the active plugin’s snapshot after shared letters or read markers change. Sends an empty `inbox_changed` event to Mail’s views. This callback never opens Vault. |
| `sent({})` | `Message[]` | Opens the writer’s copies in Files and sorts them newest first. Reading either list requires no transaction. |
| `send({to, subject, body, in_reply_to})` | `{ state: number, id: string }` | Looks up the recipient’s key, seals both copies, posts a notice if necessary and appends the letter to the writer’s file for that recipient. |
| `mark_read({id})` | `null` | Remembers a 16-byte letter ID expressed as 32 hexadecimal characters. Repeating an ID has no effect. One shared marker per ID lets offline reads on different devices merge. |
| `badge({})` | `{ count: number, notices: Notice[] }` | Uses the cached inbox or tries to read it once. A signed-out caller or a failed initial read gets an empty badge. A later call can retry. |

### Home notices

The count includes every unread letter the plugin could open. The badge includes up to eight recent notices with an unsigned 64-bit `id`, sender as `title`, subject as `text`, `path` set to `/l/<letter-id>` and `at` in Unix seconds. Title and text are limited to 80 characters each. A collision between notice IDs keeps one notice and counts both letters. Use the full 32-digit lowercase hexadecimal letter ID in links.

Inbox reads and read marks can emit `badge_changed({badge})` when the value changes. The badge adds no polling. The page follows a link once, on its first successful inbox read. Unknown IDs leave the inbox open.

### Sending and replying

Use another account’s name for `to`. The subject must fit on one line and within 200 UTF-8 bytes. The body can contain up to 16,384 UTF-8 bytes. At least one field must contain non-whitespace text. For a new letter pass an empty string as `in_reply_to`. For a reply pass the original 32-character letter ID.

```ts
import { clientPlugin } from "@psibase/common-lib";
import type { Events, Methods } from "./ui/src/plugin";

const mail = clientPlugin<Methods, Events>();
const result = await mail.call("send", {
    to: "bob",
    subject: "Lunch",
    body: "Does noon work?",
    in_reply_to: "",
});
```

| State | Meaning |
| --- | --- |
| 1 | Sent. The result includes the new hexadecimal ID. |
| 2 | The recipient has no suitable key yet. |
| 3 | No such recipient account exists. |
| 4 | The recipient’s key changed. Review the change before trying again. |

States 2 through 4 return an empty ID and leave the letter unsent. Input errors, host failures and rejected transactions can also reject the call. A first send normally requires two transactions. The notice is recorded before the file is written. If that write fails, a notice can exist without a letter. Do not treat a notice as delivery confirmation.

Mail requires Files’ `app_file` and `app_write_if` methods. Each send reads the outbox with its content ID and writes only against that version. A missing file permits creation only. If another device writes first, Mail reads the new version and appends the same sealed letter, with at most three write attempts in total. If the sealed pair is already present, the send succeeds without another write. The ID stays inside the sealed copies.

Only an explicit version conflict triggers a retry. Mail reports other failures, including unsupported versions of Files, without making an unconditional write. After a timeout, check Sent before sending again. A separate call to `send` creates a new letter ID.

### Message fields and storage

`Message` includes `id`, `from`, `to`, `subject`, `first_line`, `body`, `time_ms`, `order_ms`, `in_reply_to` and `unread`. Render the body as plain text. The preview takes the first nonempty line and fits it into 140 characters. The sender supplies the timestamp in milliseconds since the Unix epoch. The JSON value can be a number or a decimal string. Sent letters always have `unread` set to false.

The displayed timestamp is `time_ms`. The folder and badge order use `order_ms`, the earlier of the writer’s time and when this device first saw the letter. Future dates therefore cannot pin a letter above newer arrivals. First-seen times stay on this device. Read markers sync under an account-specific digest of the letter ID.

Files stores both sealed copies under `apps/mail/to/<recipient>` in the writer’s account. The recipient component uses the account number’s canonical text. Keep a leading `#` when present. Each packed file has a 1,000,000-byte limit. Adding a letter can evict older entries. A verified copy already fetched into the recipient’s [shared history](Delivery.md) remains readable.

## Transactions on mail

| Action | Authorization and result |
| --- | --- |
| `notify({to})` | The transaction sender is the writer. The recipient must exist and differ from the writer. Repeating this action preserves a single notice keyed by recipient and writer. |
| `clear({from})` | The transaction sender is the recipient. Supply at most 200 writer accounts. Missing rows are skipped. This removes notices only. Reading a letter does not call this action. |

Both actions return no value and emit no events. The account pair appears in chain state. Query access controls do not conceal that state from node operators.

## Queries on mail+1

Use the Mail host for HTTP requests. The HTTP service alone calls `serveSys(request, _socket, user)` on `mail+1`. It supplies the authenticated account. An anonymous request or a forwarded request with no account receives an empty inbox and `false` for `noticed`. The query API accepts no account override.

Fetch the binary schema with `GET /pql-schema`. Prepare the following selection with a PQL client and send the packed request to `POST /pql` using `application/octet-stream`. Decode the binary reply with the same schema and inspect query errors. The [schema text](../rust/r-mail/query.graphql) shows the fields and types.

```graphql
query {
  notices { from hasNextPage endCursor }
  noticed(to: "bob")
}
```

- `notices(after: String)` lists the current account’s writers in account-number order, up to 100 per page. Omit `after` for the first page. While `hasNextPage` is true, pass `endCursor` unchanged as the next exclusive cursor. An invalid cursor is a field error.
- `noticed(to: String!)` asks whether the current account already left a notice for that recipient. An invalid account string yields false.

The HTTP handler falls back to the app’s site in Files for other requests. The [transaction annotations](mail.rs) and [HTTP annotations](mail-rpc.rs) describe the exact service interfaces for PsiDE’s schema viewer.
