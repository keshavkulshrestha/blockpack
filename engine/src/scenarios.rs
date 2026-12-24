use serde::Serialize;
use crate::types::{Tx, USABLE_BLOCK_WEIGHT};

#[derive(Debug, Clone, Serialize)]
pub struct ScenarioMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub default_weight_limit: u32,
    pub tx_count: usize,
}

/// Tiny deterministic xorshift64 PRNG (zero extra crates, reproducible demos).
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % (hi - lo + 1))
    }
}

pub fn list_scenarios() -> Vec<ScenarioMeta> {
    let ids = ["realistic_mempool", "cpfp_tight_weight", "diamond_dag"];
    ids.into_iter()
        .filter_map(|id| {
            let (meta, _) = load_scenario(id)?;
            Some(meta)
        })
        .collect()
}

pub fn load_scenario(id: &str) -> Option<(ScenarioMeta, Vec<Tx>)> {
    match id {
        "cpfp_tight_weight" => {
            let raw = include_str!("../tests/fixtures/cpfp_tight_weight.json");
            let txs: Vec<Tx> = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
            let meta = ScenarioMeta {
                id: id.to_string(),
                name: "CPFP Tight Weight Trap".to_string(),
                description: "Classic 4-tx case where naive greedy misses a 50,000 sat child because its parent pays only 0.5 sat/vB.".to_string(),
                default_weight_limit: 1_400,
                tx_count: txs.len(),
            };
            Some((meta, txs))
        }
        "diamond_dag" => {
            let raw = include_str!("../tests/fixtures/diamond_dag.json");
            let txs: Vec<Tx> = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
            let meta = ScenarioMeta {
                id: id.to_string(),
                name: "Diamond DAG (Shared Ancestor)".to_string(),
                description: "Two siblings (B, C) share parent A and feed grandchild D — catches double-counting bugs.".to_string(),
                default_weight_limit: 1_600,
                tx_count: txs.len(),
            };
            Some((meta, txs))
        }
        "realistic_mempool" => {
            let txs = generate_realistic_mempool(2026_12_24);
            let meta = ScenarioMeta {
                id: id.to_string(),
                name: "Realistic Mempool (180 txs + CPFP Clusters)".to_string(),
                description: "Deterministic mempool with standalone txs (1–120 sat/vB), 18 stuck-parent CPFP pairs, and multi-hop chains.".to_string(),
                default_weight_limit: 160_000,
                tx_count: txs.len(),
            };
            Some((meta, txs))
        }
        "custom" => Some((
            ScenarioMeta {
                id: "custom".to_string(),
                name: "Custom Mempool".to_string(),
                description: "User-supplied JSON transactions.".to_string(),
                default_weight_limit: USABLE_BLOCK_WEIGHT,
                tx_count: 0,
            },
            Vec::new(),
        )),
        _ => None,
    }
}

fn generate_realistic_mempool(seed: u64) -> Vec<Tx> {
    let mut rng = Rng(seed);
    let mut txs = Vec::new();

    // 1. Standalone background transactions across diverse fee-rate bands.
    for i in 0..120 {
        let weight = (rng.range(450, 2_200) as u32) & !3; // multiple of 4 WU
        let sat_vb = match rng.range(0, 9) {
            0..=2 => rng.range(1, 8),    // low fee
            3..=5 => rng.range(10, 28),  // mid fee
            6..=7 => rng.range(30, 55),  // elevated fee
            _ => rng.range(60, 120),     // high fee
        };
        let fee = sat_vb * (weight as u64 / 4);
        txs.push(Tx {
            txid: format!("tx_{i:03}"),
            fee,
            weight,
            parents: Vec::new(),
        });
    }

    // 2. 18 CPFP parent-child pairs (low-fee stuck parent rescued by high-fee child).
    for c in 0..18 {
        let p_weight = (rng.range(900, 2_400) as u32) & !3;
        let p_sat_vb = rng.range(1, 4);
        let p_fee = p_sat_vb * (p_weight as u64 / 4);
        let p_id = format!("cpfp_p_{c:02}");

        let c_weight = (rng.range(500, 1_100) as u32) & !3;
        let c_sat_vb = rng.range(85, 220);
        let c_fee = c_sat_vb * (c_weight as u64 / 4);
        let c_id = format!("cpfp_c_{c:02}");

        txs.push(Tx {
            txid: p_id.clone(),
            fee: p_fee,
            weight: p_weight,
            parents: Vec::new(),
        });
        txs.push(Tx {
            txid: c_id,
            fee: c_fee,
            weight: c_weight,
            parents: vec![p_id],
        });
    }

    // 3. 4 multi-hop 3-tx chains where the grandchild pays for two low-fee ancestors.
    for k in 0..4 {
        let g_id = format!("chain_{k}_root");
        let m_id = format!("chain_{k}_mid");
        let l_id = format!("chain_{k}_leaf");

        let g_w = (rng.range(700, 1_400) as u32) & !3;
        let m_w = (rng.range(700, 1_400) as u32) & !3;
        let l_w = (rng.range(500, 900) as u32) & !3;

        txs.push(Tx {
            txid: g_id.clone(),
            fee: 2 * (g_w as u64 / 4),
            weight: g_w,
            parents: Vec::new(),
        });
        txs.push(Tx {
            txid: m_id.clone(),
            fee: 3 * (m_w as u64 / 4),
            weight: m_w,
            parents: vec![g_id],
        });
        txs.push(Tx {
            txid: l_id,
            fee: rng.range(160, 280) * (l_w as u64 / 4),
            weight: l_w,
            parents: vec![m_id],
        });
    }

    // 4. 3 mini diamond DAGs.
    for d in 0..3 {
        let a = format!("dia_{d}_A");
        let b = format!("dia_{d}_B");
        let c = format!("dia_{d}_C");
        let leaf = format!("dia_{d}_D");

        txs.push(Tx { txid: a.clone(), fee: 200, weight: 800, parents: vec![] });
        txs.push(Tx { txid: b.clone(), fee: 1_200, weight: 800, parents: vec![a.clone()] });
        txs.push(Tx { txid: c.clone(), fee: 1_800, weight: 800, parents: vec![a] });
        txs.push(Tx { txid: leaf, fee: 65_000, weight: 700, parents: vec![b, c] });
    }

    txs
}