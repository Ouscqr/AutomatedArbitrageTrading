# Polymarket Arbitrage Trading Bot 🤖📈

A High-Frequency Trading (HFT) and Arbitrage bot built in Rust and Python for the Polymarket prediction market. This bot specifically targets crypto-related markets (like BTC price predictions) by cross-referencing real-time Binance data to execute high-speed, profitable trades.

## Features 🚀
- **High-Speed Execution (Rust):** Core trading logic and websocket connections are handled in Rust for maximum performance and minimal latency.
- **Python Bridge:** Utilizes the official Polymarket Python SDK for market discovery and API key management.
- **Auto-Rollover & Auto-Sell:** Automatically cycles between expiring short-term markets and auto-sells positions when take-profit thresholds are met.
- **Binance Integration:** Connects to Binance websockets/API to track underlying asset momentum (e.g., BTC/USDT) before the prediction market reacts.
- **Safety First:** Includes a Dry Run mode to test strategies without risking real capital, and an emergency Panic Cancel feature.

## Requirements 🛠️
- [Rust](https://www.rust-lang.org/tools/install) (cargo)
- Python 3.11+
- A Polymarket Account (with Polygon USDC)

## Installation 📦

1. **Clone the repository:**
   ```bash
   git clone https://github.com/Ouscqr/AutomatedArbitrageTrading.git
   cd AutomatedArbitrageTrading
   ```

2. **Install Python Dependencies:**
   ```bash
   pip install -r requirements.txt # (Make sure py_clob_client, dotenv, etc. are installed)
   ```

3. **Environment Setup:**
   Rename `.env.example` to `.env` and add your Polymarket credentials:
   ```env
   POLYMARKET_API_KEY=your_api_key_here
   POLYMARKET_SECRET=your_api_secret_here
   POLYMARKET_PASSPHRASE=your_passphrase_here
   POLYMARKET_PRIVATE_KEY=your_wallet_private_key
   POLYMARKET_WALLET_ADDRESS=your_wallet_address
   ```
   *(Note: Do NOT share your `.env` file!)*

## Usage 💻

Run the bot through the cargo CLI. The application exposes a control panel with several commands:

```bash
# Start Live Trading (Warning: Uses real funds!)
cargo run --bin poly_clean -- start

# Start Dry Run (Safe: Simulates trades, tracks virtual PnL)
cargo run --bin poly_clean -- dry

# Audit Account (Check current USDC balances and open allowances)
cargo run --bin poly_clean -- audit

# Panic Cancel (Instantly cancel ALL open orders on the account)
cargo run --bin poly_clean -- cancel

# Redeem Winnings (Claim payouts for resolved markets)
cargo run --bin poly_clean -- redeem
```

## Disclaimer ⚠️
This software is for educational purposes only. Trading on prediction markets carries significant financial risk. The developers of this tool are not responsible for any financial losses incurred while using this bot.
