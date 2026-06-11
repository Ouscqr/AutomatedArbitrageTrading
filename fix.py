import os
from py_clob_client.client import ClobClient
from dotenv import load_dotenv

# 1. Load the Environment
load_dotenv()

host = "https://clob.polymarket.com"
chain_id = 137  # Polygon mainnet
private_key = os.getenv("POLYMARKET_PRIVATE_KEY") 

if not private_key:
    print("❌ Error: Missing POLYMARKET_PRIVATE_KEY in .env")
    exit(1)

print(f"⏳ Connecting with Private Key: {private_key[:6]}...")

try:
    # 2. Initialize Client (Official Docs Way)
    client = ClobClient(
        host=host,
        chain_id=chain_id,
        key=private_key,  # Signer required for L1 methods
        # signature_type=0  # EOA (Standard Wallet)
    )

    # 3. Create a new API key
    print("⏳ Requesting new API Key from Polymarket...")
    creds = client.create_api_key()

    print("\n✅ SUCCESS! HERE ARE YOUR NEW KEYS:")
    print("-------------------------------------")
    print(f"POLYMARKET_API_KEY={creds.api_key}")
    print(f"POLYMARKET_SECRET={creds.api_secret}")
    print(f"POLYMARKET_PASSPHRASE={creds.api_passphrase}")
    print("-------------------------------------")
    print("👉 Copy these into your .env file immediately.")

except Exception as e:
    print("\n❌ FAILED to create key.")
    print(f"Error details: {e}")
    # Common fix for '400' errors
    if "400" in str(e):
        print("\n💡 HINT: A 400 error often means your system clock is out of sync.")
        print("   Try running this in terminal: sudo sntp -sS time.apple.com")