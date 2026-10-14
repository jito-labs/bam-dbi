use std::{env, error::Error, io};

use reqwest::Client;
use serde_json::{json, Value};
use solana_hash::Hash;
use solana_keypair::{read_keypair_file, Keypair, Signer};
use solana_message::{v0, v1, Address, Instruction, VersionedMessage};
use solana_system_interface::instruction::transfer;
use solana_transaction::{versioned::VersionedTransaction, Transaction};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let payer_path = required("PAYER_KEYPAIR")?;
    let payer = read_keypair_file(&payer_path)
        .map_err(|error| io::Error::other(format!("read payer keypair {payer_path}: {error}")))?;
    let recipient = match env::var("RECIPIENT") {
        Ok(value) if !value.is_empty() => value.parse()?,
        _ => payer.pubkey(),
    };
    let lamports: u64 = env::var("LAMPORTS")
        .unwrap_or_else(|_| "1".to_owned())
        .parse()?;

    let rpc_url = required("SOLANA_RPC_URL")?;
    let blockhash = latest_blockhash(&Client::new(), &rpc_url).await?;
    let memo_bytes = env_or("MEMO_BYTES", 0)?;
    let versions = env::var("TX_VERSION").unwrap_or_else(|_| "v0".to_owned());
    let mut wire_transactions = Vec::new();
    for (index, version) in versions.split(',').map(str::trim).enumerate() {
        // Each transfer adds its bundle index to the amount so every
        // transaction in a mixed bundle has a distinct signature.
        let transaction = signed_transfer(
            version,
            &payer,
            &recipient,
            lamports + index as u64,
            memo_bytes,
            blockhash.clone(),
        )?;
        // Use wincode for the wire layout: bincode/serde does not produce the
        // SIMD-0385 layout for v1 transactions.
        let wire_transaction = wincode::serialize(&transaction)?;
        println!(
            "transaction_signature={} transaction_version={version} transaction_bytes={}",
            transaction.signatures[0],
            wire_transaction.len()
        );
        wire_transactions.push(wire_transaction);
    }

    let credential_path = required("BAM_QUIC_KEYPAIR")?;
    let credential = read_keypair_file(&credential_path).map_err(|error| {
        io::Error::other(format!("read QUIC credential {credential_path}: {error}"))
    })?;
    bam_quic::send_bundle(&required("BAM_QUIC_ADDR")?, &credential, &wire_transactions).await?;

    println!("quic_stream_acknowledged=true");
    Ok(())
}

async fn latest_blockhash(client: &Client, url: &str) -> Result<Hash, Box<dyn Error>> {
    let response: Value = client
        .post(url)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "getLatestBlockhash",
            "params": []
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if let Some(error) = response.get("error") {
        return Err(io::Error::other(format!("Solana RPC error: {error}")).into());
    }
    response
        .pointer("/result/value/blockhash")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::other("Solana RPC response did not contain a blockhash"))?
        .parse()
        .map_err(Into::into)
}

fn required(name: &str) -> Result<String, io::Error> {
    env::var(name).map_err(|_| io::Error::other(format!("{name} is required")))
}

const MEMO_PROGRAM_ID: Address =
    Address::from_str_const("MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr");

/// Build and sign a transfer as a legacy, v0, or v1 transaction, optionally
/// followed by a memo of `memo_bytes` bytes to exercise the size limits.
fn signed_transfer(
    version: &str,
    payer: &Keypair,
    recipient: &Address,
    lamports: u64,
    memo_bytes: usize,
    blockhash: Hash,
) -> Result<VersionedTransaction, Box<dyn Error>> {
    let mut instructions = vec![transfer(&payer.pubkey(), recipient, lamports)];
    if memo_bytes > 0 {
        instructions.push(Instruction::new_with_bytes(
            MEMO_PROGRAM_ID,
            &vec![b'x'; memo_bytes],
            vec![],
        ));
    }

    let message = match version {
        "legacy" => {
            return Ok(Transaction::new_signed_with_payer(
                &instructions,
                Some(&payer.pubkey()),
                &[payer],
                blockhash,
            )
            .into())
        }
        "v0" => VersionedMessage::V0(v0::Message::try_compile(
            &payer.pubkey(),
            &instructions,
            &[],
            blockhash,
        )?),
        // v1 carries compute settings in the message header. An unset
        // compute-unit or loaded-accounts-data-size limit means 0, so set both.
        // The memo program costs about 350 CUs per byte and loads about 75 KB
        // of account data, so a large memo needs a higher compute-unit limit.
        "v1" => VersionedMessage::V1(v1::Message::try_compile_with_config(
            &payer.pubkey(),
            &instructions,
            blockhash,
            v1::TransactionConfig::empty()
                .with_compute_unit_limit(env_or(
                    "COMPUTE_UNIT_LIMIT",
                    if memo_bytes > 0 { 1_400_000 } else { 200_000 },
                )?)
                .with_loaded_accounts_data_size_limit(env_or(
                    "LOADED_ACCOUNTS_DATA_SIZE_LIMIT",
                    128 * 1024,
                )?)
                .with_priority_fee(env_or("PRIORITY_FEE_LAMPORTS", 0)?),
        )?),
        other => {
            return Err(io::Error::other(format!(
                "TX_VERSION entries must be legacy, v0, or v1, not {other}"
            ))
            .into())
        }
    };
    Ok(VersionedTransaction::try_new(message, &[payer])?)
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> Result<T, Box<dyn Error>>
where
    T::Err: Error + 'static,
{
    match env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value.parse()?),
        _ => Ok(default),
    }
}
