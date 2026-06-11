use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;
use futures_util::{StreamExt, SinkExt};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::sleep;
use crate::polymarket::MarketSnapshot;
use lazy_static::lazy_static;
use crate::binance;

lazy_static! {
    static ref MARKET_SNAPSHOT: Mutex<MarketSnapshot> = Mutex::new(MarketSnapshot::default());
}

pub fn get_price_snapshot() -> (f64, f64) {
    if let Ok(lock) = MARKET_SNAPSHOT.lock() {
        return (lock.best_bid, lock.best_ask);
    }
    (0.0, 0.0)
}

pub async fn start_ws_feed(token_yes: String, token_no: String) {
    // 1. Start Binance Feed (Dependencies)
    binance::start_feed().await;
    
    // 2. Start Polymarket Feed
    tokio::spawn(async move {
        keep_listening_to_polymarket(token_yes, token_no).await;
    });
}

pub fn print_spread_gui(bid: f64, ask: f64, btc_price: f64) {
    let spread = ask - bid;
    use std::io::{self, Write};
    // \r returns cursor to start of line. 
    // We pad with spaces at the end to overwrite longer previous lines.
    print!("\r🚀 BTC: ${:.2} | 🇺🇸 POLY: {:.3} / {:.3} (Spread: {:.3})      ", 
        btc_price, bid, ask, spread);
    let _ = io::stdout().flush();
}

async fn keep_listening_to_polymarket(token_yes: String, token_no: String) {
    let url = Url::parse("wss://ws-subscriptions-clob.polymarket.com/ws/market").unwrap();

    // LOCAL STATE (Price -> Size)
    // We use u64 as key (Price * 100_000_000) to avoid float sorting issues.
    // BTreeMap keeps keys sorted.
    use std::collections::BTreeMap;
    let mut bids_map: BTreeMap<u64, f64> = BTreeMap::new();
    let mut asks_map: BTreeMap<u64, f64> = BTreeMap::new();

    loop {
        match connect_async(url.clone()).await {
            Ok((ws_stream, _)) => {
                println!("✅ Connected to Polymarket WebSocket");
                let (mut write, mut read) = ws_stream.split();

                // Subscribe
                let sub_msg = json!({
                    "assets_ids": [token_yes, token_no],
                    "type": "market"
                });
                
                if let Err(e) = write.send(Message::Text(sub_msg.to_string())).await {
                    eprintln!("❌ Failed to send subscription: {}", e);
                    continue;
                }

                while let Some(msg) = read.next().await {
                    match msg {
                        Ok(Message::Text(text)) => {
                            let mut events = Vec::new();
                            match serde_json::from_str::<Value>(&text) {
                                Ok(val) => {
                                    if let Some(arr) = val.as_array() {
                                        events = arr.clone();
                                    } else if val.is_object() {
                                        events.push(val);
                                    }
                                },
                                Err(e) => {
                                    eprintln!("⚠️ JSON Parse Error: {} | Text: {}", e, text);
                                    continue;
                                }
                            }

                            for event in events {
                                let asset_id = event.get("asset_id").and_then(|v| v.as_str()).unwrap_or("");
                                
                                // Only process updates for the YES token (Main Liquidity)
                                if asset_id == token_yes {
                                    
                                    // 1. Process Updates (Asks)
                                    if let Some(asks) = event.get("asks").and_then(|v| v.as_array()) {
                                        for item in asks {
                                            if let (Some(p_str), Some(s_str)) = (
                                                item.get("price").and_then(|v| v.as_str()),
                                                item.get("size").and_then(|v| v.as_str())
                                            ) {
                                                if let (Ok(p_f64), Ok(s_f64)) = (p_str.parse::<f64>(), s_str.parse::<f64>()) {
                                                    let key = (p_f64 * 100_000_000.0).round() as u64;
                                                    if s_f64 == 0.0 {
                                                        asks_map.remove(&key);
                                                    } else {
                                                        asks_map.insert(key, s_f64);
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // 2. Process Updates (Bids)
                                    if let Some(bids) = event.get("bids").and_then(|v| v.as_array()) {
                                        for item in bids {
                                            if let (Some(p_str), Some(s_str)) = (
                                                item.get("price").and_then(|v| v.as_str()),
                                                item.get("size").and_then(|v| v.as_str())
                                            ) {
                                                if let (Ok(p_f64), Ok(s_f64)) = (p_str.parse::<f64>(), s_str.parse::<f64>()) {
                                                    let key = (p_f64 * 100_000_000.0).round() as u64;
                                                    if s_f64 == 0.0 {
                                                        bids_map.remove(&key);
                                                    } else {
                                                        bids_map.insert(key, s_f64);
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // 3. Recalculate Best Prices & Update Snapshot
                                    if let Ok(mut lock) = MARKET_SNAPSHOT.lock() {
                                        // Best Ask = Min Key
                                        if let Some((min_key, _)) = asks_map.iter().next() {
                                            lock.best_ask = *min_key as f64 / 100_000_000.0;
                                        } else {
                                            lock.best_ask = 0.0; // Empty Book
                                        }

                                        // Best Bid = Max Key
                                        if let Some((max_key, _)) = bids_map.iter().next_back() {
                                            lock.best_bid = *max_key as f64 / 100_000_000.0;
                                        } else {
                                            lock.best_bid = 0.0;
                                        }
                                    }
                                }
                            }
                        }
                        Ok(Message::Close(_)) => {
                            eprintln!("⚠️ Polymarket WS Closed");
                            break;
                        }
                        Err(e) => {
                            eprintln!("❌ Polymarket WS Error: {}", e);
                            break;
                        }
                        _ => {}
                    }
                }
            }
            Err(e) => {
                eprintln!("⚠️ Failed to connect to Polymarket WS: {}", e);
                sleep(Duration::from_secs(5)).await;
            }
        }
        sleep(Duration::from_secs(1)).await;
    }
}
