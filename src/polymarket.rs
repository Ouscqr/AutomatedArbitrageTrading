use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
pub struct OrderLevel {
    pub price: String,
    pub size: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct Orderbook {
    pub bids: Vec<OrderLevel>,
    pub asks: Vec<OrderLevel>,
    pub hash: Option<String>,
}

#[derive(Default)]
pub struct MarketSnapshot {
    pub best_bid: f64,
    pub best_ask: f64,
    pub orderbook: Orderbook,
}

pub async fn fetch_orderbook(token_id: &str) -> Result<MarketSnapshot, Box<dyn std::error::Error>> {
    let url = format!("https://clob.polymarket.com/book?token_id={}", token_id);
    let resp = reqwest::get(&url).await?;
    
    // Get raw text first to debug if parsing fails
    let text = resp.text().await?;
    
    // Attempt parse
    match serde_json::from_str::<Orderbook>(&text) {
        Ok(mut book) => {
            // Sort Bids: Descending (Highest Price First)
            book.bids.sort_by(|a, b| {
                let price_a = a.price.parse::<f64>().unwrap_or(0.0);
                let price_b = b.price.parse::<f64>().unwrap_or(0.0);
                price_b.partial_cmp(&price_a).unwrap_or(std::cmp::Ordering::Equal)
            });

            // Sort Asks: Ascending (Lowest Price First)
            book.asks.sort_by(|a, b| {
                let price_a = a.price.parse::<f64>().unwrap_or(f64::MAX);
                let price_b = b.price.parse::<f64>().unwrap_or(f64::MAX);
                price_a.partial_cmp(&price_b).unwrap_or(std::cmp::Ordering::Equal)
            });

            // Extract Best Prices
            let best_bid = book.bids.first()
                .and_then(|b| b.price.parse::<f64>().ok())
                .unwrap_or(0.0);
                
            let best_ask = book.asks.first()
                .and_then(|a| a.price.parse::<f64>().ok())
                .unwrap_or(1.0); // Default high if no sellers

            Ok(MarketSnapshot {
                best_bid,
                best_ask,
                orderbook: book,
            })
        },
        Err(e) => {
            // CRITICAL: Print raw response to see what's wrong (e.g. 404, invalid JSON, empty)
            eprintln!("❌ Failed to parse Orderbook. Token ID: {}", token_id);
            eprintln!("📜 Raw Response: {}", text);
            Err(Box::new(e))
        }
    }
}

pub fn print_spread(snap: &MarketSnapshot) {
    if snap.best_ask > 0.0 || snap.best_bid > 0.0 {
        println!("📊 Market Spread:");
        println!("   🟢 Best Bid: {:.4}", snap.best_bid);
        println!("   🔴 Best Ask: {:.4}", snap.best_ask);
        
        // True Spread
        let spread = snap.best_ask - snap.best_bid;
        println!("   ↔️  True Spread: {:.4}", spread);
    } else {
        println!("⚠️  Orderbook is empty or incomplete.");
    }
}
