use std::str::FromStr;
use std::env;
use std::sync::Arc;
use tokio::sync::Mutex; // If needed for shared client, but we init locally for now

// SDK Imports
// (LocalSigner imported inside execute_trade to avoid conflict)
use chrono::{TimeDelta, Utc};
use polymarket_client_sdk::clob::types::request::{
    BalanceAllowanceRequest, UpdateBalanceAllowanceRequest,
};
use polymarket_client_sdk::clob::types::{Amount, OrderType};
pub use polymarket_client_sdk::clob::types::Side; // Re-export for main.rs
use polymarket_client_sdk::clob::{Client, Config};
use polymarket_client_sdk::types::Decimal;
use polymarket_client_sdk::POLYGON;
use rust_decimal_macros::dec;

// Constants
const USDC_TOKEN_ID: &str = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174";
const CTF_EXCHANGE: &str = "0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E";

pub struct MarketDetails {
    pub yes_id: String,
    pub no_id: String,
    pub question: String,
    pub strike_price: f64,
    pub end_time_ms: u64,
}

pub fn find_market() -> Option<MarketDetails> {
    use std::process::Command;
    use serde_json::Value;

    // Keep Python Discovery for now (it works well)
    let output = Command::new("python3")
        .arg("bridge.py")
        .arg("find-market")
        .output()
        .ok()?;
    
    let json_out = String::from_utf8_lossy(&output.stdout);
    match serde_json::from_str::<Value>(&json_out) {
        Ok(response) => {
            if response["status"] == "success" {
                let yes = response["yes_id"].as_str()?;
                let no = response["no_id"].as_str()?;
                let q = response.get("question").and_then(|v| v.as_str()).unwrap_or("?");
                let strike = response.get("strike_price").and_then(|v| v.as_f64()).unwrap_or(0.0);
                
                // Parse End Time
                let end_iso = response.get("end_date_iso").and_then(|v| v.as_str()).unwrap_or("");
                let end_time = chrono::DateTime::parse_from_rfc3339(end_iso)
                    .map(|dt| dt.timestamp_millis() as u64)
                    .unwrap_or(0);

                println!("🔎 Discovered Market: {}", q);
                println!("   🎯 Strike Price: ${:.2}", strike);
                println!("   ⏰ Closes At: {}", end_iso);
                println!("   ✅ YES ID: {}...", &yes[0..10]);
                println!("   ❌ NO ID:  {}...", &no[0..10]);

                return Some(MarketDetails {
                    yes_id: yes.to_string(),
                    no_id: no.to_string(),
                    question: q.to_string(),
                    strike_price: strike,
                    end_time_ms: end_time,
                });
            }
        },
        Err(_) => {}
    }
    None
}

// Ethers Imports for Manual Approval
use ethers::prelude::*;
use std::convert::TryFrom;

pub async fn approve_usdc(pk: &str) -> anyhow::Result<()> {
    println!("🛡️ Initiating USDC Approval (Ethers)...");
    
    // 1. Setup Provider & Wallet
    let provider = Provider::<Http>::try_from("https://polygon-rpc.com")?;
    let wallet: LocalWallet = pk.parse::<LocalWallet>()?.with_chain_id(137u64);
    let client = SignerMiddleware::new(provider, wallet);
    let client_arc = Arc::new(client);

    // 2. Define Contract
    let usdc_addr = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174".parse::<Address>()?;
    let ctf_exchange_addr = "0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E".parse::<Address>()?;

    // Minimal ABI for approve
    abigen!(
        IERC20,
        r#"[
            function approve(address spender, uint256 amount) external returns (bool)
        ]"#
    );

    let contract = IERC20::new(usdc_addr, client_arc.clone());

    // 3. Send Transaction
    let max_approval = U256::MAX;
    println!("⏳ Sending Approve Transaction...");
    let call = contract.approve(ctf_exchange_addr, max_approval);
    let pending_tx = call.send().await?;
    
    let tx_hash = pending_tx.tx_hash().clone();
    println!("✅ Approval Sent! Hash: {:?}", tx_hash);
    let receipt = pending_tx.await?;
    println!("🎉 Approval Mined! Block: {:?}", receipt.map(|r| r.block_number));
    
    Ok(())
}

// REDEEM FUNCTION
pub async fn redeem_market(pk: &str, condition_id_str: &str) -> anyhow::Result<()> {
    println!("💸 REDEEMING WINNINGS for Condition: {}", condition_id_str);
    
    // 1. Setup Provider & Wallet
    let provider = Provider::<Http>::try_from("https://polygon-rpc.com")?;
    let wallet: LocalWallet = pk.parse::<LocalWallet>()?.with_chain_id(137u64);
    let client = SignerMiddleware::new(provider, wallet);
    let client_arc = Arc::new(client);

    // 2. CTF Contract
    let ctf_addr = "0x4D97DCd97eC945f40cF65F87097ACE5EA0476045".parse::<Address>()?;
    let usdc_addr = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174".parse::<Address>()?;

    abigen!(
        IConditionalTokens,
        r#"[
            function redeemPositions(address collateralToken, bytes32 parentCollectionId, bytes32 conditionId, uint[] indexSets) external
        ]"#
    );

    let contract = IConditionalTokens::new(ctf_addr, client_arc.clone());

    // 3. Prepare Args
    let parent_collection_id = [0u8; 32]; // Base ID
    let condition_id = condition_id_str.parse::<H256>()?;
    let index_sets = vec![U256::from(1), U256::from(2)]; // Outcome 1 and Outcome 2
    
    println!("⏳ Sending Redeem Transaction...");
    let call = contract.redeem_positions(usdc_addr, parent_collection_id, condition_id.into(), index_sets);
    
    match call.send().await {
        Ok(pending) => {
             let tx_hash = pending.tx_hash().clone();
             println!("✅ Redeem Sent! Hash: {:?}", tx_hash);
             let receipt = pending.await?;
             println!("🎉 Redeem Mined! Check Wallet.");
        },
        Err(e) => {
            eprintln!("❌ Redeem Failed: {:?}", e);
            // Likely "No positions" or "Already redeemed"
        }
    }
    
    Ok(())
}

fn get_signer(pk: &str) -> alloy_signer_local::LocalSigner<alloy_signer::k256::ecdsa::SigningKey> {
    use alloy_signer::Signer;
    use std::str::FromStr;
    alloy_signer_local::LocalSigner::from_str(pk).expect("Invalid PK").with_chain_id(Some(POLYGON))
}

pub async fn cancel_all_orders(pk: &str) {
    println!("🧹 Checking for open orders to cancel...");
    
    let signer = get_signer(pk);
    let config = Config::builder().use_server_time(true).build();
    if let Ok(c) = Client::new("https://clob.polymarket.com", config) {
        if let Ok(auth_client) = c.authentication_builder(&signer).authenticate().await {
            // Cancel All
            println!("💥 Canceling ALL Open Orders...");
            let _ = auth_client.cancel_all_orders().await;
        }
    }
}

pub async fn audit_account(pk: &str) {
    println!("🕵️ AUDITING ACCOUNT POSITIONS...");
    
    let signer = get_signer(pk);
    let config = Config::builder().use_server_time(true).build();
    
    if let Ok(c) = Client::new("https://clob.polymarket.com", config) {
        if let Ok(auth_client) = c.authentication_builder(&signer).authenticate().await {
             println!("🔑 Account: {:?}", signer.address());
             
             // Check Balance (Collateral)
             let bal_req = BalanceAllowanceRequest::default();
             if let Ok(bal) = auth_client.balance_allowance(bal_req).await {
                 println!("💰 Collateral (USDC): {:?}", bal.balance); 
                 for (spender, allow) in bal.allowances {
                     println!("   🛡️ Allowance for {:?}: {}", spender, allow);
                 }
             }
             println!("📝 Checking Open Orders...");
             // No direct 'get open orders' here, but cancel_all is the safety guard.
        }
    }
}

// EXECUTE TRADE
pub async fn execute_trade(token_id: &str, price: f64, size: f64, side: Side) {
    let side_str = if side == Side::Buy { "BUY" } else { "SELL" };
    println!("⚡ HFT EXECUTING (SDK): {}ing {} of {} @ {}", side_str, size, token_id, price);

    let pk = env::var("POLYMARKET_PRIVATE_KEY").expect("PK missing");
    
    // Alloy Signer setup
    use alloy_signer_local::LocalSigner; 
    use alloy_signer::Signer; // Trait for with_chain_id
    
    let signer = LocalSigner::from_str(&pk).expect("Invalid PK").with_chain_id(Some(POLYGON));

    // SDK Config
    let config = Config::builder().use_server_time(true).build();
    let client_res = Client::new("https://clob.polymarket.com", config);

    match client_res {
        Ok(c) => {
             // Authenticate
             match c.authentication_builder(&signer).authenticate().await {
                 Ok(auth_client) => {
                     println!("🔑 Derived Address: {:?}", signer.address());

                     // 1. Check Reported Balance & Allowance
                     let bal_req = BalanceAllowanceRequest::default();
                     let bal_res = auth_client.balance_allowance(bal_req).await;
                     
                     // Check if we need to approve (ONLY IF BUYING)
                     let mut needs_approval = true;
                     
                     // Optimization: Skip Approval for Sells (Assuming CTF Exchange is approved, or not needed for partials? 
                     // Safe bet: Only Check USDC Allowance if Burning USDC (Buying))
                     if side == Side::Sell {
                         needs_approval = false; 
                     }

                     if side == Side::Buy {
                        if let Ok(ref bal) = bal_res {
                         // CTF Exchange Address - Parse to SDK Address type
                         let exchange_str = "0x4bfb41d5b3570defd03c39a9a4d8de6bd8b8982e";
                         // Use FromStr to parse safely
                         use std::str::FromStr;
                         use polymarket_client_sdk::types::Address; // Ensure Address is imported
                         
                         if let Ok(exchange_addr) = Address::from_str(exchange_str) {
                             if let Some(allowance_str) = bal.allowances.get(&exchange_addr) {
                                 if allowance_str != "0" && allowance_str != "0.0" {
                                     println!("✅ Allowance already set: {}", allowance_str);
                                     needs_approval = false;
                                 }
                             }
                         }
                     }
                     } // End if Side::Buy

                     if needs_approval {
                         println!("🛡️ Allowance is 0. Running Approval...");
                         if let Err(e) = approve_usdc(&pk).await {
                             eprintln!("⚠️ Approval Failed: {:?}", e);
                         }
                         // Sync update after approval
                         let _ = auth_client.update_balance_allowance(UpdateBalanceAllowanceRequest::default()).await;
                     } else {
                         println!("⏩ Skipping Approval (Already Authorized)");
                     }
                     
                     println!("💰 API Reported Balance: {:?}", bal_res);
                     
                     // 2. Build Order
                     let price_dec = Decimal::from_f64_retain(price).unwrap_or(dec!(0.5)).round_dp(2);
                     let size_dec = Decimal::from_f64_retain(size).unwrap_or(dec!(5.0)).round_dp(2);
                     
                     println!("📝 Building Order: Price={:?}, Size={:?}", price_dec, size_dec);

                     let limit_order_builder = auth_client
                        .limit_order()
                        .token_id(token_id)
                        .order_type(OrderType::GTC) 
                        .price(price_dec)
                        .size(size_dec)
                        .side(side);

                     match limit_order_builder.build().await {
                         Ok(order) => {
                             // Sign
                             match auth_client.sign(&signer, order).await {
                                 Ok(signed_order) => {
                                     // Post
                                     println!("🚀 Sending Order...");
                                     let resp = auth_client.post_order(signed_order).await;
                                     match resp {
                                         Ok(r) => println!("🎉 ORDER SENT: {:?}", r),
                                         Err(e) => eprintln!("❌ API Reject: {:?}", e),
                                     }
                                 },
                                 Err(e) => eprintln!("❌ Signing Failed: {:?}", e),
                             }
                         },
                         Err(e) => eprintln!("❌ Build Failed: {:?}", e),
                     }
                 },
                 Err(e) => eprintln!("❌ Auth Failed: {:?}", e),
             }
        },
        Err(e) => eprintln!("❌ Client Init Failed: {:?}", e),
    }
}
