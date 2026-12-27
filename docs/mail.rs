/// @action notify
/// @brief Record that the sender has letters for one recipient.
/// A sender and recipient share one notice for this direction. Calling again
/// leaves the same row in place. The pair reveals who wrote to whom. The
/// service stores no subject, body, file address, timestamp or unread count.
/// @param to Existing recipient account. The action rejects a missing account or the sender’s own account.
/// @auth The authenticated action sender is the writer. A caller cannot specify another writer in the parameters.
/// @return No value. An invalid recipient aborts the action.
/// @emits No events. The recipient discovers senders with the notices query.
/// @example {"sender":"alice","service":"mail","method":"notify","data":{"to":"bob"}}
fn notify() {}

/// @action clear
/// @brief Remove selected notices from the caller’s inbox.
/// Only notices addressed to the caller are eligible. Missing entries and
/// repeated names are harmless. This leaves the sender’s files and the
/// receiver’s fetched letters and read marks unchanged. A later notify can restore
/// the pair.
/// @param from List of up to 200 sender accounts. An empty list leaves the inbox unchanged. The limit counts duplicates.
/// @auth The authenticated action sender is the recipient whose notices can be removed.
/// @return No value. A list longer than 200 aborts before any removal.
/// @emits No events.
/// @example {"sender":"bob","service":"mail","method":"clear","data":{"from":["alice"]}}
fn clear() {}

/// @type Notice
/// @brief A durable sender and recipient pair. The primary key sorts first by recipient, then by sender.
/// The opposite direction is a separate row. Presence does not guarantee
/// that the file still exists, that a new letter arrived or that one is unread.
/// @field to Account whose inbox includes the notice. Only this account can clear it.
/// @field from Writer whose Mail folder holds the sealed copies for this recipient.
/// @example {"to":"bob","from":"alice"}
struct Notice;

/// @type AccountNumber
/// @brief A Psibase account identified by its unsigned 64-bit account number.
/// Use the platform account codec for the wire representation. Some account
/// numbers use a canonical text beginning with #. Display that value intact
/// and avoid conversion to a JavaScript number.
/// @example "bob"
struct AccountNumber;
