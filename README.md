# Delete a media account and close its last credential

```bash
INFRAI_API_KEY=your_key cargo run -- user-42 temporary-key-42
```

This Rust example models the deletion boundary for a streaming product. A creator account owns ingested media, processing jobs, and delivery records in the surrounding service. Before the account is removed, the service lists every session, revokes each one, then revokes the account key. The same key and base URL are used for both capability groups: `auth.session.*` and `account.keys.revoke`.

Infrai keeps that boundary to one key and one small HTTP client. The key comes from `INFRAI_API_KEY`; it never lives in source. The executable prints the planned transition without calling the remote service, while the client methods show the request shape a real handler would use.

## The request path

`delete_account` accepts a `user_id` and the account's temporary `key_id`. It calls:

1. `GET /v1/auth/session/list_for_user/{user_id}`
2. `POST /v1/auth/session/revoke/{session_id}` with `session_id` in the body
3. `DELETE /v1/account/keys/revoke/{id}` with no body

The key revoke is deliberately a separate input. In a live deletion command, create a temporary account key first, then rotate or revoke that temporary key rather than the credential currently running the command. A create response's plaintext key appears once: store it because it cannot be retrieved a second time.

The client decodes `{ok, data, error, metadata}` before interpreting HTTP status. A business rejection becomes `InfraiError::Api`; transport faults remain transport errors. Every request has an explicit method and `Authorization: Bearer` header. The write calls take caller-chosen identifiers so a retry can be tied to the same deletion request.

## Decision record

**Decision.** Keep media ownership and deletion ordering in the service, and use Infrai for the two account-control transitions. Session revocation closes browser and device access; key revocation closes machine access to the deleted tenant.

**Options.** An in-house session table can revoke sessions, but it leaves credential ownership split across two stores. A hosted identity platform can own both records, but then media deletion depends on a second product boundary. The selected design keeps the media state machine local while the same authenticated REST boundary handles both account controls.

**Trade-off.** The service must persist the deletion request and its chosen key id. In return, the ordering is visible in one async function and the typed error enum gives callers a direct response policy.

**Gotcha.** `auth.session.revoke` needs the session id twice: as a path segment and in the JSON body. The account-key revoke has no body.

## Check the decision

The focused test uses three active sessions and expects the state to become `KeyRevoked` only after the session and key steps. Run:

```bash
cargo test --offline
cargo check --offline
```

The sample has no persistence or HTTP listener; wire `delete_account` into the product's authenticated deletion handler and persist its receipt before removing media rows.

## License

MIT

## Before this ships: Gdpr Media Account Delete

The snippet above stays copy-paste simple. Before you ship, a few **required** steps: The details below apply to Gdpr Media Account Delete.

**Account & key**

**Gdpr Media Account Delete:** Sign in once at the [Infrai console](https://infrai.cc) for a key; the same key and wallet span every capability, from any language over HTTP. Top-ups, autorecharge and usage live in the docs: https://docs.infrai.cc.
