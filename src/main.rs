mod binance;
mod polymarket;
mod bridge;
mod strategy;
mod poly_ws;

use std::env;
use std::time::Duration;
use tokio::time::{sleep, Instant};

#[tokio::main]
async fn main() {
    env_logger::init();
    dotenv::dotenv().ok();

    let args: Vec<String> = env::args().collect();
    
    // Default to HELP if no args
    if args.len() < 2 {
        print_help();
        return;
    }

    match args[1].as_str() {
        "start" => start_hft(false).await,
        "dry" => start_hft(true).await,
        "audit" => run_audit().await,
        "cancel" => run_cancel().await,
        "redeem" => run_redeem().await,
        "help" => print_help(),
        _ => {
            println!("❌ Unknown command: {}", args[1]);
            print_help();
        }
    }
}

fn print_help() {
    println!("🤖 Polymarket HFT Bot - Control Panel");
    println!("-------------------------------------");
    println!("Usage: cargo run --bin poly_clean -- <COMMAND>");
    println!();
    println!("Commands:");
    println!("  start    -> 🚀 Start the HFT Arbitrage Loop (DANGEROUS: Buys with real money)");
    println!("  dry      -> 🔫 Dry Run Loop (Safe: Simulates trades only)");
    println!("  audit    -> 🕵️  Check Balance & Allowances");
    println!("  cancel   -> 🛑 Panic Cancel ALL Open Orders");
    println!("  redeem   -> 💸 Redeem Winnings (Hardcoded Markets)");
    println!();
}

async fn run_audit() {
    let pk = env::var("POLYMARKET_PRIVATE_KEY").unwrap_or_default();
    if pk.is_empty() {
        println!("❌ POLYMARKET_PRIVATE_KEY is missing!");
        return;
    }
    bridge::audit_account(&pk).await;
}

async fn run_cancel() {
    let pk = env::var("POLYMARKET_PRIVATE_KEY").unwrap_or_default();
    if pk.is_empty() {
        println!("❌ POLYMARKET_PRIVATE_KEY is missing!");
        return;
    }
    bridge::cancel_all_orders(&pk).await;
}

async fn run_redeem() {
    let pk = env::var("POLYMARKET_PRIVATE_KEY").unwrap_or_default();
    if pk.is_empty() {
        println!("❌ PK missing"); 
        return;
    }
    
    // 1. Market 1 (1768184100)
    let c1 = "0x37b08d7257771b9921579fdd7757e9c3d50b96badafd1c498b60bb86e7abd12c";
    let _ = bridge::redeem_market(&pk, c1).await;
    
    // 2. Market 2 (1768183200)
    let c2 = "0xf95cc6ea98aae553271f1ceb5d4e6cc51df2c9cf697955d5490f9a0c352fb033";
    let _ = bridge::redeem_market(&pk, c2).await;
}

// STRUCT for Position Tracking
#[derive(Debug, Clone)]
struct Position {
    token_id: String,
    size: f64,
    entry_price: f64,
    side: strategy::Signal,
    timestamp: Instant,
}

async fn start_hft(dry_run: bool) {
    println!("🤖 Starting HFT Arbitrage Bot (Auto-Rollover + Auto-Sell Mode)...");

    // SAFETY: Cancel all orders on startup
    run_cancel().await;

    // TRACKING: WebSocket Handle to kill zombie tasks
    let mut ws_handle: Option<tokio::task::JoinHandle<()>> = None;

    // INFINITE LOOP: Market Lifecycle (Discovery -> Trade -> Rollover)
    loop {
        // Kill previous WS task if it exists
        if let Some(handle) = ws_handle.take() {
            println!("💀 Killing previous WebSocket task...");
            handle.abort();
        }

        // 1. Market Discovery
        let mut market_opt: Option<bridge::MarketDetails> = None;
        while market_opt.is_none() {
            println!("🔍 Looking for active Bitcoin market...");
            market_opt = bridge::find_market();
            if market_opt.is_none() {
                println!("💤 No market found. Retrying in 5s...");
                sleep(Duration::from_secs(5)).await;
            }
        }
        let market = market_opt.unwrap();
        
        let token_yes = market.yes_id.clone();
        let token_no = market.no_id.clone();
        
        println!("✅ Connected to Market: {}", market.question);
        
        let end_time_dt = chrono::DateTime::from_timestamp_millis(market.end_time_ms as i64)
            .unwrap_or_default();
        println!("⏰ Market Closes at: {} (Timestamp: {})", end_time_dt, market.end_time_ms);

        // 2. Start WebSocket Feed
        let yes_clone = token_yes.clone();
        let no_clone = token_no.clone();
        
        // Spawn WS Listener and store handle
        ws_handle = Some(tokio::spawn(async move {
            poly_ws::start_ws_feed(yes_clone, no_clone).await;
        }));

        // 3. Trade Loop (Inner Loop)
        let mut last_trade_time = Instant::now() - Duration::from_secs(60);
        let mut last_btc_price: Option<f64> = None; // For momentum tracking
        
        // POSITIONS TRACKING
        let mut positions: Vec<Position> = Vec::new();

        // SESSION STATS
        let mut session_pnl = 0.0;
        let mut session_buys = 0;
        let mut session_sells = 0;
        let mut session_volume = 0.0;

        loop {
            // CHECK EXPIRY (Auto-Rollover Check)
            if market.end_time_ms > 0 {
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64;
                
                // Buffer: 30 seconds before close
                if now_ms >= (market.end_time_ms - 30_000) {
                    println!("\n🛑 MARKET CLOSING SOON (30s buffer). Switching Markets...");
                    
                    // --- SESSION SUMMARY ---
                    println!("\n📊 === MARKET SESSION SUMMARY === 📊");
                    println!("🏷️  Market: {}", market.question);
                    println!("🛒 Trades Taken (Buys): {}", session_buys);
                    println!("💸 Scalps Closed (Sells): {}", session_sells);
                    println!("📈 Total Volume: ${:.2}", session_volume);
                    println!("💰 Realized PnL: ${:.2}", session_pnl);
                    
                    let open_positions_val: f64 = positions.iter().map(|p| p.size * p.entry_price).sum();
                    println!("💼 Open Positions (At Close): {} (Value: ${:.2})", positions.len(), open_positions_val);
                    if !positions.is_empty() {
                        println!("   (These positions are now bets on the Settlement)");
                    }
                    println!("==================================\n");
                    // -----------------------

                    break; 
                }
            }

            // Access Shared State (Price)
            let (bid, ask) = poly_ws::get_price_snapshot(); 
            
            // ----------------------------------------------------
            // 🔄 AUTO-SELL LOGIC (SCALPING)
            // ----------------------------------------------------
            let mut positions_to_keep = Vec::new();
            for pos in positions {
                let mut sold = false;
                
                let current_value = match pos.side {
                    strategy::Signal::Yes => bid,
                    strategy::Signal::No => 1.0 - ask,
                };
                
                // PROFIT CHECK: > Entry + $0.02
                if current_value >= (pos.entry_price + 0.02) {
                    // SELL!
                    let profit = (current_value - pos.entry_price) * pos.size;
                    
                    println!("\n💰 TAKE PROFIT TRIGGERED! Entry: ${:.2}, Current: ${:.2} (Time: {:?})", 
                        pos.entry_price, current_value, pos.timestamp.elapsed());
                    
                    if dry_run {
                        println!("🔫 DRY RUN SELL! Selling {} of {:?} (Profit: ${:.2})", 
                            pos.size, pos.side, profit);
                    } else {
                        // EXECUTE SELL
                        bridge::execute_trade(&pos.token_id, current_value, pos.size, bridge::Side::Sell).await;
                    }

                    // Update Stats
                    session_sells += 1;
                    session_pnl += profit;

                    sold = true;
                }
                
                if !sold {
                    positions_to_keep.push(pos);
                }
            }
            positions = positions_to_keep;
            // ----------------------------------------------------


            // Fetch Binance Price
            if let Some(btc_price) = binance::get_latest_price().await {
                
                // GUI (Throttled to 1s)
                static mut LAST_PRINT: Option<Instant> = None;
                unsafe {
                    let now = Instant::now();
                    if LAST_PRINT.is_none() || now.duration_since(LAST_PRINT.unwrap()) > Duration::from_secs(1) {
                        // Show PnL in GUI
                        print!("\r🚀 BTC: ${:.2} | 🇺🇸 Price: {:.2}/{:.2} | 💼 Pos: {} | 💰 PnL: ${:.2}      ", 
                            btc_price, bid, ask, positions.len(), session_pnl);
                        use std::io::{self, Write};
                        let _ = io::stdout().flush();
                        LAST_PRINT = Some(now);
                    }
                }

                // SAFETY: Cooldown (10s)
                if last_trade_time.elapsed() < Duration::from_secs(10) {
                    sleep(Duration::from_millis(100)).await;
                    continue;
                }
                
                // Check Arbitrage (MOMENTUM MODE)
                if let Some((signal, price, size)) = strategy::check_for_arbitrage(
                    bid, 
                    ask, 
                    btc_price, 
                    last_btc_price, // Passing Previous Price for Delta Calc
                    market.strike_price
                ) {
                    println!("\n🚨 SNIPING {:?} @ {} (Size: {}) because BTC is {}", signal, price, size, btc_price);
                    
                    let target_token = match signal {
                        strategy::Signal::Yes => &token_yes,
                        strategy::Signal::No => &token_no,
                    };
                    
                    if dry_run {
                         println!("🔫 DRY RUN BUY! Would have bought {:?} @ ${:.2} (Size: {:.2})", signal, price, size);
                         positions.push(Position {
                             token_id: target_token.clone(),
                             size: size,
                             entry_price: price,
                             side: signal,
                             timestamp: Instant::now(),
                         });
                    } else {
                        // REAL TRADE
                        bridge::execute_trade(target_token, price, size, bridge::Side::Buy).await;
                        positions.push(Position {
                             token_id: target_token.clone(),
                             size: size,
                             entry_price: price,
                             side: signal,
                             timestamp: Instant::now(),
                         });
                    }

                    // Update Stats
                    session_buys += 1;
                    session_volume += size * price;

                    last_trade_time = Instant::now();
                    println!("💤 Trade Fired. Entering Safety Sleep (10s)...");
                    sleep(Duration::from_secs(10)).await;
                }
                
                // Update Previous Price for next tick
                last_btc_price = Some(btc_price);
            }
            // Small throttle to prevent CPU burn
            sleep(Duration::from_millis(50)).await;
        }

        // POST-MARKET CLEANUP
        // Cancel all orders before switching to new market
        run_cancel().await;
        println!("🔄 Rollover Initiated. Searching for next market...");
        sleep(Duration::from_secs(5)).await; // Give API a breath
    }
}