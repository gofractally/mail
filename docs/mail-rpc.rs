/// @action serveSys
/// @brief Handle Mail queries and site requests on behalf of the HTTP service.
/// GET /pql-schema serves the packed query schema. POST /pql accepts a
/// prepared binary query. Other requests fall through to the Mail site
/// stored in Files. The query service reads notices without modifying them.
/// @param request Incoming HTTP request for Mail, including its target and binary body.
/// @param _socket Optional socket identifier supplied by the HTTP service. Mail completes the request synchronously and ignores this identifier.
/// @param user Optional authenticated account supplied by the HTTP service. A visitor receives an empty sender list and false for noticed. Requests forwarded without a user have the same restrictions.
/// @auth Only the HTTP service can invoke this action. Clients use the HTTP endpoints and cannot supply an arbitrary reader.
/// @return An HTTP reply if a PQL endpoint or site file handled the request. Otherwise no reply. Calls from another service abort.
/// @emits No events.
/// @example GET /pql-schema
fn serveSys() {}

/// @type HttpRequest
/// @brief Request delivered by the HTTP service to Mail. Identity comes from the separate user argument.
/// @field host Host of the request, normally the Mail account on the current network.
/// @field method HTTP verb. Fetch the schema with GET and send a prepared query with POST.
/// @field target Request target, including the path and any query string. Use /pql-schema or /pql for notice queries.
/// @field contentType Media type of the body. Send application/octet-stream for the packed query.
/// @field headers HTTP request headers provided by the host.
/// @field body Request bytes. A PQL request contains the prepared query signature and encoded query. Schema reads need no body.
struct HttpRequest;

/// @type HttpHeader
/// @brief One name and value pair carried with a request or reply.
/// @field name HTTP header name, for example ETag.
/// @field value The value for this occurrence of the header.
struct HttpHeader;

/// @type HttpReply
/// @brief HTTP response from the PQL handler or the site file server.
/// @field status HTTP status code. A successful query still requires decoding the PQL result and checking its field errors.
/// @field contentType Media type of the returned payload.
/// @field body Response bytes. Decode PQL responses against the schema used to prepare the query.
/// @field headers Additional response headers. For schema reads these can include a cache validator.
struct HttpReply;

/// @type AccountNumber
/// @brief Psibase account number for the authenticated reader, when supplied.
/// The server derives the inbox owner and the writer for noticed from this
/// identity. The caller supplies no identity field in a query. Preserve the
/// canonical text for account numbers that cannot be rendered as a name.
/// @example "bob"
struct AccountNumber;
