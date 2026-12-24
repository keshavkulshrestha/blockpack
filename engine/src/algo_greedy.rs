use std::collections::HashSet;
use crate::dag::Mempool;
use crate::types::BlockResult;

/// Naive greedy block assembler:
/// At each step, pick the highest individual fee/weight transaction whose
/// parents are already included and that fits in the remaining block weight.
/// This intentionally misses CPFP packages where a high-fee child pays for a low-fee parent.
pub fn build_block(mempool: &Mempool, weight_limit: u32) -> BlockResult {
    let mut included: HashSet<String> = HashSet::new();
    let mut selected_txids: Vec<String> = Vec::new();
    let mut total_fee: u64 = 0;
    let mut total_weight: u32 = 0;

    loop {
        let remaining_weight = weight_limit.saturating_sub(total_weight);

        let best = mempool
            .txs
            .values()
            .filter(|tx| {
                !included.contains(&tx.txid)
                    && tx.weight <= remaining_weight
                    && tx
                        .parents
                        .iter()
                        .all(|p| included.contains(p) || !mempool.txs.contains_key(p))
            })
            .max_by(|a, b| {
                a.cmp_feerate(b)
                    .then_with(|| a.txid.cmp(&b.txid)) // deterministic tie-break
            });

        let Some(tx) = best else {
            break;
        };

        included.insert(tx.txid.clone());
        selected_txids.push(tx.txid.clone());
        total_fee += tx.fee;
        total_weight += tx.weight;
    }

    let utilization_pct = if weight_limit == 0 {
        0.0
    } else {
        (total_weight as f64 / weight_limit as f64) * 100.0
    };

    BlockResult {
        algorithm: "greedy".to_string(),
        selected_txids,
        total_fee,
        total_weight,
        usable_weight: weight_limit,
        utilization_pct,
        rescued_parents: Vec::new(),
    }
}
