import os
import random
from py_clob_client.client import ClobClient
from eth_account import Account
from dotenv import load_dotenv

load_dotenv()

# 1. Load & Clean Private Key
pk = os.getenv("POLYMARKET_PRIVATE_KEY")
if not pk:
    print("❌ Error: Missing POLYMARKET_PRIVATE_KEY in .env")
    exit(1)

if not pk.startswith("0x"):
    pk = "0x" + pk

def force_create():
    # 2. Derive Address (To verify who we are acting as)
    try:
        acct = Account.from_key(pk)
        print(f"🔧 acting as Wallet: {acct.address}")
    except Exception as e:
        print(f"❌ Private Key Invalid: {e}")
        exit(1)

    # 3. Connect
    host = "https://clob.polymarket.com"
    chain_id = 137
    client = ClobClient(host=host, chain_id=chain_id, key=pk, signature_type=0)

    # 4. FORCE CREATION with Random Nonce
    # This bypasses "Time Sync" and "Already Used" errors
    random_nonce = random.randint(1_000_000, 9_999_999)
    print(f"⏳ Sending Request with Random Nonce: {random_nonce}...")

    try:
        creds = client.create_api_key(nonce=random_nonce)
        
        print("\n🎉 SUCCESS! NEW KEYS GENERATED:")
        print("---------------------------------------------------")
        print(f"POLYMARKET_API_KEY={creds.api_key}")
        print(f"POLYMARKET_SECRET={creds.api_secret}")
        print(f"POLYMARKET_PASSPHRASE={creds.api_passphrase}")
        print("---------------------------------------------------")
        print(f"POLYMARKET_WALLET_ADDRESS={acct.address}")
        print("---------------------------------------------------")
        print("👉 UPDATE YOUR .env NOW")

    except Exception as e:
        print("\n❌ STILL FAILED.")
        print(f"Error: {e}")
        if "400" in str(e):
            print("\n⚠️ DIAGNOSIS: If this account is brand new, you might need to")
            print("   enable trading on the Polymarket website first (Depost/Proxy setup).")
        elif "429" in str(e):
            print("\n⚠️ DIAGNOSIS: You are rate limited. Wait 2 minutes.")

if __name__ == "__main__":
    force_create()