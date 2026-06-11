use crate::polymarket::MarketSnapshot;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Signal {
    Yes,
    No,
}

pub fn check_for_arbitrage(
    bid: f64,
    ask: f64,
    current_price: f64,
    prev_price: Option<f64>,
    strike_price: f64, // Kept for safety (Don't buy YES if price is already way below strike? Optional strictness)
) -> Option<(Signal, f64, f64)> {
    
    // SAFETY: Spread check
    let spread = ask - bid;
    if spread > 0.10 { return None; }

    // 1. MOMENTUM LOGIC (HFT Sniping)
    let jump_threshold = 50.0;
    
    if let Some(last) = prev_price {
        let delta = current_price - last;
        
        // JUMP UP -> BUY YES
        if delta > jump_threshold {
            // Price exploded up $50+ in 1 tick.
            // Snipe YES at current ASK (plus aggression)
            println!("🚀 DETECTED HUGE JUMP! +${:.2}", delta);
            
            if ask < 0.99 {
                let price = (ask + 0.01).min(0.99); // Aggressive
                let size = 2.0 / price;
                return Some((Signal::Yes, price, size));
            }
        }
        
        // JUMP DOWN -> BUY NO
        if delta < -jump_threshold {
            // Price dumped $50+ in 1 tick.
            // Snipe NO.
            println!("📉 DETECTED HUGE DUMP! ${:.2}", delta);
            
            // Buy NO means Sell YES or Buy NO token.
            // Aggressive NO Buy: (1.0 - Bid) + 0.01
             let raw_price = (1.0 - bid) + 0.01;
             let price = raw_price.clamp(0.02, 0.98);
             
             let price = (price * 100.0).round() / 100.0;
             if price > 0.0 {
                 let size = 2.0 / price; 
                 return Some((Signal::No, price, size));
             }
        }
    }

    None
}

// Keeping old function signature just in case to avoid breaking other things temporarily
pub fn calculate_trade(
    binance_price: f64, 
    snapshot: &MarketSnapshot, 
    strike_price: f64
) -> Option<(String, f64)> {
     None
}
