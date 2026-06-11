import sys
import json
import os
import time
import requests
from datetime import datetime, timezone
from py_clob_client.client import ClobClient
from py_clob_client.clob_types import ApiCreds, OrderArgs, OrderType, BalanceAllowanceParams

from dotenv import load_dotenv

load_dotenv()



# MONKEYPATCH TO SPY ON HMAC
import py_clob_client.headers.headers as headers_mod
import py_clob_client.signing.hmac as hmac_mod
import base64

original_build = hmac_mod.build_hmac_signature
def spied_build(secret, timestamp, method, requestPath, body=None):
    if body:
        message = str(timestamp) + str(method) + str(requestPath)
        message += str(body).replace("'", '"')
        print(f"🐍 SPY MSG: {message}")
        
    # Spy on Secret
    b64_sec = base64.urlsafe_b64decode(secret)
    print(f"🐍 SPY SECRET HEX: {b64_sec.hex()}")

    sig = original_build(secret, timestamp, method, requestPath, body)
    print(f"🐍 SPY SIGNATURE: {sig}")
    return sig
headers_mod.build_hmac_signature = spied_build

def fetch_binance_open(target_ts):
    """
    Fetches the Open Price of the 15m candle starting at target_ts from Binance.
    """
    try:
        # Binance API: Klines
        # startTime in ms
        url = "https://api.binance.com/api/v3/klines"
        params = {
            "symbol": "BTCUSDT",
            "interval": "15m",
            "startTime": int(target_ts * 1000),
            "limit": 1
        }
        resp = requests.get(url, params=params, timeout=5).json()
        # Response: [[Open Time, Open, High, Low, Close, ...], ...]
        if isinstance(resp, list) and len(resp) > 0:
            return float(resp[0][1]) # Index 1 is Open Price
    except Exception as e:
        sys.stderr.write(f"Binance Error: {e}\n")
    return 0.0

def main():
    # 1. Load ALL Keys (Private Key + API Keys)
    pk = os.getenv("POLYMARKET_PRIVATE_KEY")
    api_key = os.getenv("POLYMARKET_API_KEY")
    secret = os.getenv("POLYMARKET_SECRET")
    passphrase = os.getenv("POLYMARKET_PASSPHRASE")

    # Basic Validation
    if not pk:
        print(json.dumps({"status": "error", "error": "Missing POLYMARKET_PRIVATE_KEY"}))
        return
    if not api_key or not secret or not passphrase:
        print(json.dumps({"status": "error", "error": "Missing API Keys (API_KEY, SECRET, or PASSPHRASE) in .env"}))
        return

    # Ensure PK format
    if not pk.startswith("0x"):
        pk = "0x" + pk

    command = sys.argv[1] if len(sys.argv) > 1 else "check-auth"

    try:
        if command == "find-market":
            # LOGIC: Deterministic Slug Construction
            # 1. We are in window [Start, Expiry]
            # 2. Slug uses Expiry Timestamp.
            # 3. If now is 11:33, window is 11:30-11:45. Slug should be 11:45.
            # 4. int(now // 900) * 900 gives Start (11:30).
            # 5. So Slug TS = Start + 900.
            
            now = time.time()
            window_start_ts = int(now // 900) * 900
            target_expiry_ts = window_start_ts + 900
            
            slug = f"btc-updown-15m-{window_start_ts}"
            
            url = f"https://gamma-api.polymarket.com/events?slug={slug}"
            
            try:
                resp = requests.get(url).json()

                if isinstance(resp, list) and len(resp) > 0:
                    event = resp[0]
                    markets = event.get("markets", [])
                    
                    if len(markets) > 0:
                        market = markets[0]
                        
                        # Parse Clob IDs
                        clob_ids = market.get("clobTokenIds")
                        if isinstance(clob_ids, str):
                            clob_ids = json.loads(clob_ids)
                        
                        if clob_ids and len(clob_ids) >= 2:
                            # Validation Logic (Expiry)
                            end_date_str = market.get("endDate")
                            if end_date_str:
                                if end_date_str.endswith('Z'):
                                    end_date_str = end_date_str[:-1] + '+00:00'
                                
                                try:
                                    end_date = datetime.fromisoformat(end_date_str)
                                    now_dt = datetime.now(timezone.utc)
                                    if end_date.tzinfo is None:
                                        end_date = end_date.replace(tzinfo=timezone.utc)
                                        
                                    if end_date < now_dt:
                                         print(json.dumps({"status": "error", "error": f"Market expired: {end_date_str}"}))
                                         return
                                         
                                    # FETCH DYNAMIC STRIKE PRICE
                                    # Strike is Open Price of the Window Start
                                    strike_price = fetch_binance_open(window_start_ts)

                                    print(json.dumps({
                                        "status": "success", 
                                        "yes_id": clob_ids[0], 
                                        "no_id": clob_ids[1],
                                        "market_slug": slug,
                                        "question": market.get("question"),
                                        "strike_price": strike_price,
                                        "volume": float(market.get("volume") or 0),
                                        "end_date_iso": end_date.isoformat()
                                    }))
                                    return

                                except Exception as e:
                                    pass
            except Exception as e:
                pass

            # Fallback
            print(json.dumps({"status": "error", "error": f"No active market found for slug {slug}"}))
            return

        # 2. Create the Credentials Object
        creds = ApiCreds(
            api_key=api_key,
            api_secret=secret,
            api_passphrase=passphrase
        )

        # 3. Initialize Client
        client = ClobClient(
            "https://clob.polymarket.com", 
            key=pk,              # L1 Key (Private Key)
            creds=creds,         # L2 Keys (API Credentials)
            chain_id=137, 
            signature_type=0     # 0 = EOA (Standard Wallet)
        )

        if command == "check-auth":
            resp = client.get_api_keys()
            print(json.dumps({"status": "success", "data": resp}))

        elif command == "balance":
            try:
                # Endpoint: /balance
                base_url = f"{client.host}/balance"
                usdc = "0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174"
                
                # Shotgun Params:
                query = f"?asset_type=collateral&token_id={usdc}&asset_address={usdc}"
                full_url = f"{client.host}/balance{query}"
                
                from py_clob_client.headers.headers import create_level_2_headers
                from py_clob_client.clob_types import RequestArgs
                
                request_args = RequestArgs(method="GET", request_path="/balance")
                headers = create_level_2_headers(client.signer, client.creds, request_args)
                
                resp = requests.get(full_url, headers=headers)
                print(json.dumps(resp.json(), default=str))

            except Exception as e:
                print(json.dumps({"status": "error", "error": str(e)}))
        
        elif command == "trade":
            token_id = sys.argv[2]
            price = float(sys.argv[3])
            size = float(sys.argv[4])
            
            order_args = OrderArgs(
                price=price,
                size=size,
                side="BUY",
                token_id=token_id,
            )
            
            resp = client.create_and_post_order(order_args)
            print(json.dumps({"status": "success", "order_id": resp.get("orderID"), "resp": resp}))

        else:
            print(json.dumps({"status": "error", "error": f"Unknown command: {command}"}))

    except Exception as e:
        print(json.dumps({"status": "error", "error": str(e)}))

if __name__ == "__main__":
    main()