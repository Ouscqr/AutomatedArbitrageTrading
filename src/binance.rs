use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;
use futures_util::{StreamExt, SinkExt}; 
use serde::Deserialize;
use serde_json::Value;
use std::sync::Mutex;
use lazy_static::lazy_static;

lazy_static! {
    static ref LATEST_PRICE: Mutex<f64> = Mutex::new(0.0);
}

#[derive(Debug, Deserialize)]
pub struct BinanceTrade {
    pub p: String, // Price
}

pub async fn get_latest_price() -> Option<f64> {
    if let Ok(lock) = LATEST_PRICE.lock() {
        if *lock > 0.0 {
            return Some(*lock);
        }
    }
    None
}

pub async fn start_feed() {
    tokio::spawn(async {
        keep_listening_to_binance().await;
    });
}

async fn keep_listening_to_binance() {
    let url = Url::parse("wss://stream.binance.com:9443/ws/btcusdt@trade").unwrap();

    loop {
        match connect_async(url.clone()).await {
            Ok((ws_stream, _)) => {
                let (_, mut read) = ws_stream.split();

                while let Some(message) = read.next().await {
                    match message {
                        Ok(Message::Text(text)) => {
                            let mut price_opt = None;
                            
                            // Try Struct Parse
                            if let Ok(trade) = serde_json::from_str::<BinanceTrade>(&text) {
                                if let Ok(p) = trade.p.parse::<f64>() {
                                    price_opt = Some(p);
                                }
                            } 
                            // Fallback
                            else if let Ok(v) = serde_json::from_str::<Value>(&text) {
                                if let Some(p) = v.get("p").and_then(|v| v.as_str()) {
                                    if let Ok(p_f64) = p.parse::<f64>() {
                                         price_opt = Some(p_f64);
                                    }
                                }
                            }
                            
                            if let Some(price) = price_opt {
                                if let Ok(mut lock) = LATEST_PRICE.lock() {
                                    *lock = price;
                                }
                            }
                        }
                        Ok(Message::Close(_)) => {
                            eprintln!("Binance connection closed.");
                            break;
                        }
                        Err(e) => {
                            eprintln!("Error reading message: {}", e);
                            break;
                        }
                        _ => {}
                    }
                }
            }
            Err(e) => {
                eprintln!("Failed to connect to Binance: {}", e);
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    }
}
