use serde::{Deserialize, Serialize};

/// Bitcoin Core consensus max block weight (4,000,000 WU).
pub const MAX_BLOCK_WEIGHT: u32 = 4_000_000;

/// Space reserved for block header, tx count, and coinbase tx
/// (matches Bitcoin Core's BlockAssembler reserve).
pub const COINBASE_RESERVE_WEIGHT: u32 = 4_000;

pub const USABLE_BLOCK_WEIGHT: u32 = MAX_BLOCK_WEIGHT - COINBASE_RESERVE_WEIGHT;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Tx {
    pub txid: String,
    pub fee: u64,              // satoshis
    pub weight: u32,           // weight units (WU)
    #[serde(default)]
    pub parents: Vec<String>,  // unconfirmed parent txids in the mempool
}

impl Tx {
    /// Exact integer cross-multiplication compare: is `self` higher feerate than `other`?
    /// Avoids floating-point rounding drift when sorting by fee / weight.
    pub fn cmp_feerate(&self, other: &Self) -> std::cmp::Ordering {
        let lhs = (self.fee as u128) * (other.weight as u128);
        let rhs = (other.fee as u128) * (self.weight as u128);
        lhs.cmp(&rhs)
    }

    pub fn sat_per_vb(&self) -> f64 {
        (self.fee as f64) / ((self.weight as f64) / 4.0)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BlockResult {
    pub algorithm: String,
    pub selected_txids: Vec<String>,
    pub total_fee: u64,
    pub total_weight: u32,
    pub usable_weight: u32,
    pub utilization_pct: f64,
    /// Low-fee parents pulled in because a high-fee child paid for them (CPFP).
    pub rescued_parents: Vec<String>,
}
