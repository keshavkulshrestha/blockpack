use std::cmp::Ordering;
use std::collections::HashSet;
use crate::dag::Mempool;
use crate::types::BlockResult;

/// Compare two feerates (fee_a / weight_a) vs (fee_b / weight_b) exactly using u128.
fn cmp_ratio(fee_a: u64, weight_a: u32, fee_b: u64, weight_b: u32) -> Ordering {
    let lhs = (fee_a as u128) * (weight_b as u128);
    let rhs = (fee_b as u128) * (weight_a as u128);
    lhs.cmp(&rhs)
}

/// Ancestor-feerate (CPFP) block assembler:
/// Repeatedly picks the unconfirmed transaction whose unconfirmed ancestor package
/// (tx + all unincluded ancestors) has the highest combined fee / weight and fits
/// in the remaining block weight.
///
/// Note: Because `included` is passed to `unconfirmed_ancestor_pkg` every step,
/// already-included ancestors are automatically excluded (no double-counting).
/// (Optimization idea for large snapshots: cache scores and only update descendants
/// via `mempool.children`, matching Bitcoin Core's `mapModifiedTx`.)
pub fn build_block(mempool: &Mempool, weight_limit: u32) -> BlockResult {
    let mut included: HashSet<String> = HashSet::new();
    let mut selected_txids: Vec<String> = Vec::new();
    let mut rescued_parents: Vec<String> = Vec::new();
    let mut total_fee: u64 = 0;
    let mut total_weight: u32 = 0;

    loop {
        let remaining_weight = weight_limit.saturating_sub(total_weight);

        let mut best: Option<(String, Vec<String>, u64, u32)> = None;

        for txid in mempool.txs.keys() {
            if included.contains(txid) {
                continue;
            }

            let pkg = mempool.unconfirmed_ancestor_pkg(txid, &included);
            if pkg.is_empty() {
                continue;
            }

            let pkg_weight: u32 = pkg
                .iter()
                .map(|id| mempool.txs[id].weight)
                .sum();

            if pkg_weight > remaining_weight {
                continue;
            }

            let pkg_fee: u64 = pkg
                .iter()
                .map(|id| mempool.txs[id].fee)
                .sum();

            let is_better = match &best {
                None => true,
                Some((best_id, _, best_fee, best_weight)) => cmp_ratio(
                    pkg_fee,
                    pkg_weight,
                    *best_fee,
                    *best_weight,
                )
                .then_with(|| txid.cmp(best_id))
                .is_gt(),
            };

            if is_better {
                best = Some((txid.clone(), pkg, pkg_fee, pkg_weight));
            }
        }

        let Some((target_id, pkg, pkg_fee, pkg_weight)) = best else {
            break;
        };

        // Any ancestor whose individual feerate is strictly below the package feerate
        // was pulled in ("rescued") by a higher-feerate descendant (CPFP).
        for id in &pkg {
            let tx = &mempool.txs[id];
            if id != &target_id
                && cmp_ratio(tx.fee, tx.weight, pkg_fee, pkg_weight).is_lt()
                && !rescued_parents.contains(id)
            {
                rescued_parents.push(id.clone());
            }
            included.insert(id.clone());
            selected_txids.push(id.clone());
        }

        total_fee += pkg_fee;
        total_weight += pkg_weight;
    }

    let utilization_pct = if weight_limit == 0 {
        0.0
    } else {
        (total_weight as f64 / weight_limit as f64) * 100.0
    };

    BlockResult {
        algorithm: "ancestor".to_string(),
        selected_txids,
        total_fee,
        total_weight,
        usable_weight: weight_limit,
        utilization_pct,
        rescued_parents,
    }
}