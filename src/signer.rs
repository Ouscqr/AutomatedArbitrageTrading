use ethers::prelude::*;
use ethers::utils::keccak256;
use ethers::abi::{encode, Token};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

// 1. Define the EIP-712 Domains and Types

#[derive(Debug, Clone)]
pub struct Order {
    pub salt: u64,
    pub maker: Address,
    pub signer: Address,
    pub taker: Address,
    pub token_id: U256,
    pub maker_amount: U256,
    pub taker_amount: U256,
    pub expiration: u64,
    pub nonce: u64,
    pub fee_rate_bps: u64,
    pub side: u8, // 0 = Buy, 1 = Sell
    pub signature_type: u8, // 0 = EOA
}

impl Order {
    // Manually implement EIP-712 Hashing
    // Reason: ethers-rs Derive macro can be finicky with custom types, manual is explicit.
    
    // TypeHash for Order
    // Order(uint256 salt,address maker,address signer,address taker,uint256 tokenId,uint256 makerAmount,uint256 takerAmount,uint256 expiration,uint256 nonce,uint256 feeRateBps,uint8 side,uint8 signatureType)
    fn type_hash(&self) -> [u8; 32] {
        keccak256(
            b"Order(uint256 salt,address maker,address signer,address taker,uint256 tokenId,uint256 makerAmount,uint256 takerAmount,uint256 expiration,uint256 nonce,uint256 feeRateBps,uint8 side,uint8 signatureType)"
        )
    }

    pub fn struct_hash(&self) -> [u8; 32] {
        let encoded = encode(&[
            Token::Uint(U256::from_big_endian(&self.type_hash())),
            Token::Uint(U256::from(self.salt)),
            Token::Address(self.maker),
            Token::Address(self.signer),
            Token::Address(self.taker),
            Token::Uint(self.token_id),
            Token::Uint(self.maker_amount),
            Token::Uint(self.taker_amount),
            Token::Uint(U256::from(self.expiration)),
            Token::Uint(U256::from(self.nonce)),
            Token::Uint(U256::from(self.fee_rate_bps)),
            Token::Uint(U256::from(self.side)),
            Token::Uint(U256::from(self.signature_type)),
        ]);
        keccak256(encoded)
    }
    
    // EIP-712 Domain Separator
    // name: "Polymarket CTF Exchange", version: "1", chainId: 137, verifyingContract: "0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E"
    pub fn domain_separator(&self) -> [u8; 32] {
        let type_hash = keccak256(b"EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)");
        let name_hash = keccak256(b"Polymarket CTF Exchange");
        let version_hash = keccak256(b"1");
        
        // Output from Python investigation or hardcoded knowledge of Polymarket Proxy
        // Exchange Address: 0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E (Polygon Mainnet)
        let verifying_contract = Address::from_str("0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E").unwrap();

        let encoded = encode(&[
            Token::Uint(U256::from_big_endian(&type_hash)),
            Token::Uint(U256::from_big_endian(&name_hash)),
            Token::Uint(U256::from_big_endian(&version_hash)),
            Token::Uint(U256::from(137)), // Polygon Chain ID
            Token::Address(verifying_contract)
        ]);
        keccak256(encoded)
    }

    pub fn hash_eip712(&self) -> [u8; 32] {
        let domain_sep = self.domain_separator();
        let struct_hash = self.struct_hash();
        
        let mut input = Vec::new();
        input.extend_from_slice(&[0x19, 0x01]);
        input.extend_from_slice(&domain_sep);
        input.extend_from_slice(&struct_hash);
        
        keccak256(&input)
    }
}

pub async fn sign_order(wallet: &LocalWallet, order: &Order) -> Result<String, Box<dyn std::error::Error>> {
    let digest = order.hash_eip712();
    let signature = wallet.sign_hash(H256::from(digest))?;
    // ethers signature serialized: r (32) + s (32) + v (1)
    Ok(format!("0x{}", signature.to_string()))
}

// L2 Header Signature (HMAC-SHA256)
use hmac::{Hmac, Mac};
use sha2::Sha256;
use base64::{Engine as _, engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD}};

pub fn sign_l2_header(
    secret: &str, 
    timestamp: u64, 
    method: &str, 
    path: &str, 
    body: &str
) -> Result<String, Box<dyn std::error::Error>> {
    let msg = format!("{}{}{}{}", timestamp, method, path, body);
    // println!("🔑 L2 SIGN DEBUG: MSG = '{}'", msg);
    
    // Decode secret: Use URL_SAFE (Padded) because NO_PAD failed (Panic).
    // If user's secret is unpadded, URL_SAFE might fail? 
    // Let's make it robust: Try NO_PAD, then URL_SAFE?
    // No, previous run showed NO_PAD failed (Panic). So Secret IS Padded (or standard).
    // But panic message said "Invalid byte 95 (_)". This implies it fell back to STANDARD.
    // So URL_SAFE_NO_PAD failed.
    // Thus Secret must be Padded (or have non-alphabet chars? No, _ is valid).
    // So assume Padded URL_SAFE.
    
    let secret = secret.trim();
    let decoded_secret = match URL_SAFE.decode(secret) {
        Ok(d) => d,
        Err(_) => {
            // If URL_SAFE (Padded) fails, maybe it IS unpadded?
            URL_SAFE_NO_PAD.decode(secret)?
        }
    };
    println!("🗝️ L2 SECRET HEX: {}", hex::encode(&decoded_secret)); // NEED hex crate? Or just format!
    
    // We don't have hex crate in deps. Use fmt.
    let hex_secret: String = decoded_secret.iter().map(|b| format!("{:02x}", b)).collect();
    println!("🗝️ L2 SECRET HEX: {}", hex_secret);
    
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(&decoded_secret)?;
    mac.update(msg.as_bytes());
    
    let result = mac.finalize();
    let sig_bytes = result.into_bytes();
    
    // Encode Signature: Return to Padded (URL_SAFE) to fix 401?
    let sig = URL_SAFE.encode(sig_bytes);
    println!("�️ L2 SIGN DEBUG: SIG = '{}'", sig);
    Ok(sig)
}
