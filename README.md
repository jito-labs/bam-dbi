# BAM Direct Bundle Ingest (DBI) examples

Rust example clients that send bundles to a BAM Node over JSON-RPC and QUIC.

**Documentation:** [bam.dev/docs/bam/dbi](https://bam.dev/docs/bam/dbi/). It covers access,
endpoints, node discovery, message formats, limits and errors.

## Run the examples

You need Rust, a funded Solana keypair and DBI credentials. These examples send a real
transaction, which spends SOL on fees.

```sh
cp .env.example .env   # then fill in your values
set -a; source .env; set +a

cargo run --release -p bam-json-rpc --example send_transfer
cargo run --release -p bam-quic --example send_transfer
```

`.env.example` explains every setting, including how to try v1 transactions and mixed
bundles.

To send transactions you have already signed, pass one to five of them, base64-encoded, in
bundle order:

```sh
cargo run --release -p bam-json-rpc -- "$SIGNED_TX_1_B64" "$SIGNED_TX_2_B64"
cargo run --release -p bam-quic -- "$SIGNED_TX_1_B64" "$SIGNED_TX_2_B64"
```
