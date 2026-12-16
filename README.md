# Jito BAM direct bundle examples

Rust reference clients for submitting ordered bundles directly to Jito BAM by
JSON-RPC or QUIC. Both clients accept one to five fully signed, serialized
Solana transactions in bundle order. The included `send_transfer` examples
build and sign a SOL transfer as a legacy, v0, or txv1 (SIMD-0385)
transaction, so each transport can be tested end to end.

These endpoints are currently for testing. Submitting a signed transaction can
spend real SOL through transaction fees and transfer instructions.

## Choose a transport

| Transport | Endpoint | Authentication | Successful client output |
| --- | --- | --- | --- |
| JSON-RPC | `https://<node-ip>:9443/api/v1/bundles` | Jito-provided UUID in `x-jito-auth` | Bundle ID in base64 and hex |
| QUIC | `<node-ip>:11228` | Jito-allowlisted Ed25519 keypair | QUIC stream acknowledgment |

Both transports use TLS. JSON-RPC runs over HTTPS on port 9443, so your
`x-jito-auth` UUID is no longer sent in plaintext. QUIC on port 11228 is
unchanged.

> **Important:** anything using port `9090` for the BAM node API should use
> `9443` instead. `9443` is the TLS version of the BAM node API, and `9090` is
> scheduled to be removed on February 1, 2027.

The credentials are separate. A JSON-RPC UUID cannot authenticate a QUIC
connection, and a QUIC keypair cannot authenticate JSON-RPC. New or changed
access can take up to 80 seconds to propagate to every BAM node.

## Find a BAM node

The BAM node registry publishes the list of healthy BAM nodes that are
accepting traffic:

| Network | Registry |
| --- | --- |
| Mainnet | `https://mainnet.registry.bam.jito.wtf/v1/nodes` |
| Testnet | `https://testnet.registry.bam.jito.wtf/v1/nodes` |

```bash
curl -sS https://mainnet.registry.bam.jito.wtf/v1/nodes | jq .
```

```json
{
  "generated_at": "2026-12-09T18:05:30.64027Z",
  "nodes": [
    { "ip": "63.254.180.11", "grpc_port": 50056, "region": "sea-mainnet-bam-1-tee" },
    { "ip": "63.254.180.13", "grpc_port": 50056, "region": "sea-mainnet-bam-2-tee" }
  ]
}
```

Use each node's `ip` with the ports in the table above. `grpc_port` is the
validator port; DBI does not use it. The `region` field is the node's name, and
the text before the first `-` is its region (`sea` is Seattle).

- **Connect by IP, not by hostname.** Each node's TLS certificate names its IP
  address. An HTTPS request to a regional DNS name fails the certificate check.
  Use normal certificate verification; no pinning or custom CA is needed.
- **Refresh the list every 60 seconds.** The registry is regenerated every
  60 seconds and only lists nodes that are healthy right now.
- **Send to the leader's node, or to every node.** To find the node the current
  leader is connected to, look up the leader in
  [`https://explorer.bam.dev/api/v1/validators`](https://explorer.bam.dev/api/v1/validators)
  and match its `bam_node_connection` to a `region` in the registry. That value
  reflects the validator's connection within about the last minute; it does not
  predict a switch. Sending to every node in the list avoids leader tracking.

The included environment template uses the Seattle node `63.254.180.11` as an
example. Replace it with an IP from the registry.

### Migrating from regional hostnames

The old `http://<region>.mainnet.bam.jito.wtf:9090/api/v1/bundles` endpoints
keep working until **February 1, 2027**, when port 9090 and the `*.bam.jito.wtf`
regional names are retired. Regional names also no longer cover every node:
each one points at a single node in its region.

| | Before | After |
| --- | --- | --- |
| JSON-RPC | `http://sea.mainnet.bam.jito.wtf:9090/api/v1/bundles` | `https://63.254.180.11:9443/api/v1/bundles` |
| QUIC | `sea.mainnet.bam.jito.wtf:11228` | `63.254.180.11:11228` |

## Prerequisites

- Rust with Cargo. The examples build with stable Rust; repository formatting
  and lint checks use nightly Rust.
- A funded Solana fee-payer keypair for the signed-transfer examples.
- A Jito-provided JSON-RPC UUID, an allowlisted QUIC keypair, or both.
- A Solana RPC URL for fetching a recent blockhash.

Use a dedicated keypair for QUIC authentication. It does not need SOL and
should not be the transaction fee payer or a trading wallet. Share only its
public key with Jito for allowlisting.

## Transaction versions and size limits

Both transports accept legacy, v0, and v1 transactions, and one bundle may mix
them. BAM reads each transaction's version from its bytes and applies the
matching size limit. There is no request option or flag for version or size.

| | Legacy / v0 | txv1 (SIMD-0385) |
| --- | --- | --- |
| Max serialized size | 1,232 bytes | 4,096 bytes |
| First wire byte | Signature count | `0x81` |
| Signatures on the wire | Before the message | After the message |
| Address lookup tables | v0 only | Not supported |
| Max accounts / instructions / signatures | Bounded by size | 64 / 64 / 12 |
| Compute budget settings | `ComputeBudget` instructions | Message header (`TransactionConfig`) |

Client-side size checks must be per version: a transaction whose first byte is
`0x81` may be up to 4,096 bytes, and any other transaction is limited to 1,232
bytes. Both clients apply this check (`max_transaction_size`) before sending.

v1 transactions land only where the `enable_tx_v1` feature
(`txv1aq4pp281K9um3tnPgkfX8UqtFT6wcVW3hNezGLL`) is active. It is active on
mainnet-beta since slot 447,120,000 (epoch 1035). BAM accepts v1 regardless,
so on a cluster without the feature a v1 bundle is acknowledged but will not
land.

When building v1 transactions:

- Set compute settings in the message header. An unset compute-unit limit or
  loaded-accounts-data-size limit means 0, so set both. The priority fee is
  total lamports, not micro-lamports per compute unit, and BAM uses it with
  the compute-unit limit to rank the transaction.
- List every account statically; v1 has no address lookup tables.
- Serialize with `wincode::serialize`. `bincode`/serde does not produce the
  SIMD-0385 wire layout, and its bytes do not parse as a transaction.
- Take signatures from the transaction object, not a fixed byte offset.

## Configure the examples

Copy the environment template and replace the values for the transport you
want to test:

```bash
cp .env.example .env
${EDITOR:-vi} .env
set -a
source .env
set +a
```

The programs read exported environment variables; they do not load `.env`
automatically. The local `.env` file and `*-keypair.json` files are ignored by
Git.

`PAYER_KEYPAIR` must point to a funded Solana JSON keypair. By default, the
signed example sends one lamport back to the payer itself. Set `RECIPIENT` to
send to a different address, and set `LAMPORTS` to change the amount.

These optional variables control the transactions the examples build:

| Variable | Default | Effect |
| --- | --- | --- |
| `TX_VERSION` | `v0` | `legacy`, `v0`, or `v1`, or a comma-separated list such as `v0,v1` for a mixed bundle of up to five transactions |
| `MEMO_BYTES` | `0` | Adds a memo of this many bytes to each transaction, to test size limits |
| `COMPUTE_UNIT_LIMIT` | `200000`, or `1400000` with a memo | v1 header compute-unit limit |
| `LOADED_ACCOUNTS_DATA_SIZE_LIMIT` | `131072` | v1 header loaded-accounts-data-size limit |
| `PRIORITY_FEE_LAMPORTS` | `0` | v1 header priority fee, in total lamports |

The memo program costs about 350 compute units per memo byte, so the largest
memo that fits the 1,400,000 compute-unit maximum is about 3,900 bytes.

## Run the JSON-RPC example

```bash
cargo run --release -p bam-json-rpc --example send_transfer
```

Expected output:

```text
transaction_signature=<base58-transaction-signature> transaction_version=v0 transaction_bytes=<size>
bundle_id=<base64-bundle-id>
bundle_id_hex=<lowercase-hex-bundle-id>
```

The bundle ID means BAM accepted the request into its ingress queue. It does
not mean the transaction was selected or landed. `bundle_id_hex` is the same
identifier encoded as lowercase hex. Use the printed transaction signature
with a Solana RPC endpoint or explorer to check landing.

## Run the QUIC example

```bash
cargo run --release -p bam-quic --example send_transfer
```

Expected output:

```text
transaction_signature=<base58-transaction-signature> transaction_version=v0 transaction_bytes=<size>
quic_stream_acknowledged=true
```

The acknowledgment means the authenticated QUIC connection was established,
one BAMB v0 frame was written to a unidirectional stream, and the peer did not
stop that stream with an error. QUIC does not return a bundle ID or landing
result. Use the printed transaction signature to check landing separately.

## Test v1 transactions

Run these with either example, replacing `bam-json-rpc` with `bam-quic` for
QUIC:

```bash
# A v1 transfer
TX_VERSION=v1 cargo run --release -p bam-json-rpc --example send_transfer

# A v1 transaction larger than the 1,232-byte legacy/v0 limit (about 2,240 bytes)
TX_VERSION=v1 MEMO_BYTES=2000 cargo run --release -p bam-json-rpc --example send_transfer

# A mixed bundle of one v0 and one v1 transaction
TX_VERSION=v0,v1 cargo run --release -p bam-json-rpc --example send_transfer
```

The examples print one `transaction_signature` line per transaction. In a
mixed bundle, each transfer adds its bundle index to `LAMPORTS` so every
transaction has a distinct signature.

## Submit an existing signed bundle

Each lower-level client accepts one to five base64-encoded, fully signed
transactions as command-line arguments. Arguments are submitted in bundle
order.

JSON-RPC:

```bash
export SIGNED_TX_1_B64='<base64-signed-transaction>'
cargo run --release -p bam-json-rpc -- "$SIGNED_TX_1_B64"
```

QUIC:

```bash
export SIGNED_TX_1_B64='<base64-signed-transaction>'
cargo run --release -p bam-quic -- "$SIGNED_TX_1_B64"
```

Add up to four more quoted transaction arguments to either command for a
multi-transaction bundle. These lower-level clients do not deserialize the
transactions, so they print the transport result but not transaction
signatures.

## Source layout

- `json-rpc/src/lib.rs`: JSON-RPC `sendBundle` client.
- `json-rpc/examples/send_transfer.rs`: signed legacy, v0, or v1 transfer over
  JSON-RPC.
- `quic/src/lib.rs`: authenticated QUIC client and BAMB v0 framing.
- `quic/examples/send_transfer.rs`: signed legacy, v0, or v1 transfer over
  QUIC.
