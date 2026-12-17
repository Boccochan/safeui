# ADR 0013: persistence and live connections as ports with contracts

- Status: **accepted** (storage and sockets implemented).
- Builds on ADR 0006 (3.4, 3.10: every external factor is an injected, typed port), ADR 0009/0010 (resources, scenarios).

## User and job
An AI agent builds apps that remember things (settings, a document in progress) and apps that stay connected (prices,
chat, presence). It needs: the screen is right for every connection state; data from outside can never put the app in a
state it could not otherwise reach; old saved data keeps working after an update; and all of it testable without a
browser, a server or a clock.

## Options (user view)
1. **Let the app call `localStorage` and `new WebSocket`.** Nothing to check; the usual failures (corrupt or old data,
   quota, a dropped connection, a message in the wrong state) are exactly what is not tested.
2. **Ports with a declared contract, run by the same checker and scenarios** (chosen). The app declares *what* is
   persisted or received; the host supplies the port; the checker runs the logic over the declared domains.

## Storage
`storage: { name, keys, version, migrate, discardOlder, status }` (SUI-SPEC-M-STORAGE). Persisted keys are plain
declared keys; reading is held to the declared domains, so stored data is just another bounded input; each older
version needs a migration run on recorded samples (real data from that version) or an explicit discard; a failed
write is a value the screen can show. Scenarios restart the app with stored, empty, corrupt, full-disk or recorded data.

## Sockets (SUI-SPEC-M-SOCKET)
A socket is an environment-owned connection state (idle, connecting, open, reconnecting, closed, failed) like a
resource: every state that shows it renders every state of it, reconnection is bounded, and each message kind declares
the fields it carries (bounded domains) and a reducer that is run over them. Scenarios script opens, drops and
messages; a message that arrives while the connection is not open is a protocol error.
A message kind carries at most one bounded payload (a message with several values is several kinds), so its reducer is
run over keys read x payload exactly like an `update`. The host owns the real WebSocket: it reports `open`, `drop` and
`close`, and gets `connect(socket, attempt)` to (re)connect, with whatever back-off it likes; the library holds no clock.

## Not decided here
Cross-tab storage events, IndexedDB queries, binary frames: they need more than a key/value port and a text message.
