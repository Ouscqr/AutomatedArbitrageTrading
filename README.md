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

## Usage 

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

