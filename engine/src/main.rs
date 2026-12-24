mod algo_ancestor;
mod algo_greedy;
mod dag;
mod scenarios;
mod types;

use axum::{
    extract::Json,
    http::StatusCode,
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use tower_http::cors::CorsLayer;
use types::{BlockResult, Tx, COINBASE_RESERVE_WEIGHT, MAX_BLOCK_WEIGHT, USABLE_BLOCK_WEIGHT};

#[derive(Debug, Deserialize)]
struct CompareRequest {
    scenario: Option<String>,
    weight_limit: Option<u32>,
    custom_txs: Option<Vec<Tx>>,
}

#[derive(Debug, Serialize)]
struct EnrichedTx {
    txid: String,
    fee: u64,
    weight: u32,
    sat_per_vb: f64,
    parents: Vec<String>,
    children_count: usize,
    in_greedy: bool,
    in_ancestor: bool,
    is_rescued_parent: bool,
}

#[derive(Debug, Serialize)]
struct FeeBucket {
    label: String,
    mempool: usize,
    greedy: usize,
    ancestor: usize,
}

#[derive(Debug, Serialize)]
struct CompareResponse {
    scenario: String,
    scenario_name: String,
    description: String,
    weight_limit: u32,
    max_block_weight: u32,
    coinbase_reserve_weight: u32,
    mempool_tx_count: usize,
    mempool_total_fee: u64,
    mempool_total_weight: u32,
    greedy: BlockResult,
    ancestor: BlockResult,
    delta_fee_sats: i128,
    delta_pct: f64,
    txs: Vec<EnrichedTx>,
    fee_buckets: Vec<FeeBucket>,
}

fn bucket_index(sat_vb: f64) -> usize {
    if sat_vb < 5.0 {
        0
    } else if sat_vb < 15.0 {
        1
    } else if sat_vb < 30.0 {
        2
    } else if sat_vb < 60.0 {
        3
    } else if sat_vb < 100.0 {
        4
    } else {
        5
    }
}

fn run_compare(req: CompareRequest) -> Result<CompareResponse, (StatusCode, String)> {
    let scenario_id = req.scenario.unwrap_or_else(|| "realistic_mempool".to_string());

    let (scenario_name, description, default_limit, raw_txs) = if let Some(custom) = req.custom_txs {
        (
            "Custom Mempool".to_string(),
            "User-supplied JSON transactions.".to_string(),
            USABLE_BLOCK_WEIGHT,
            custom,
        )
    } else {
        let Some((meta, txs)) = scenarios::load_scenario(&scenario_id) else {
            return Err((StatusCode::BAD_REQUEST, format!("Unknown scenario: {scenario_id}")));
        };
        (meta.name, meta.description, meta.default_weight_limit, txs)
    };

    let weight_limit = match req.weight_limit {
        Some(w) if w > 0 => w.min(USABLE_BLOCK_WEIGHT),
        _ => default_limit,
    };

    let mp = dag::Mempool::from_txs(raw_txs.clone());
    let greedy = algo_greedy::build_block(&mp, weight_limit);
    let ancestor = algo_ancestor::build_block(&mp, weight_limit);

    let greedy_set: HashSet<&str> = greedy.selected_txids.iter().map(String::as_str).collect();
    let anc_set: HashSet<&str> = ancestor.selected_txids.iter().map(String::as_str).collect();
    let rescued_set: HashSet<&str> = ancestor.rescued_parents.iter().map(String::as_str).collect();

    let labels = ["0–5", "5–15", "15–30", "30–60", "60–100", "100+"];
    let mut mp_counts = [0usize; 6];
    let mut g_counts = [0usize; 6];
    let mut a_counts = [0usize; 6];

    let mut enriched = Vec::with_capacity(raw_txs.len());
    let mut mempool_total_fee: u64 = 0;
    let mut mempool_total_weight: u32 = 0;

    for tx in raw_txs {
        let svb = tx.sat_per_vb();
        let bi = bucket_index(svb);
        let in_g = greedy_set.contains(tx.txid.as_str());
        let in_a = anc_set.contains(tx.txid.as_str());
        let is_rescued = rescued_set.contains(tx.txid.as_str());
        let children_count = mp.children.get(&tx.txid).map_or(0, Vec::len);

        mp_counts[bi] += 1;
        if in_g {
            g_counts[bi] += 1;
        }
        if in_a {
            a_counts[bi] += 1;
        }

        mempool_total_fee += tx.fee;
        mempool_total_weight += tx.weight;

        enriched.push(EnrichedTx {
            txid: tx.txid,
            fee: tx.fee,
            weight: tx.weight,
            sat_per_vb: (svb * 100.0).round() / 100.0,
            parents: tx.parents,
            children_count,
            in_greedy: in_g,
            in_ancestor: in_a,
            is_rescued_parent: is_rescued,
        });
    }

    let fee_buckets = (0..6)
        .map(|i| FeeBucket {
            label: format!("{} sat/vB", labels[i]),
            mempool: mp_counts[i],
            greedy: g_counts[i],
            ancestor: a_counts[i],
        })
        .collect();

    let delta_fee_sats = ancestor.total_fee as i128 - greedy.total_fee as i128;
    let delta_pct = if greedy.total_fee == 0 {
        0.0
    } else {
        ((delta_fee_sats as f64 / greedy.total_fee as f64) * 10_000.0).round() / 100.0
    };

    Ok(CompareResponse {
        scenario: scenario_id,
        scenario_name,
        description,
        weight_limit,
        max_block_weight: MAX_BLOCK_WEIGHT,
        coinbase_reserve_weight: COINBASE_RESERVE_WEIGHT,
        mempool_tx_count: enriched.len(),
        mempool_total_fee,
        mempool_total_weight,
        greedy,
        ancestor,
        delta_fee_sats,
        delta_pct,
        txs: enriched,
        fee_buckets,
    })
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "usable_block_weight": USABLE_BLOCK_WEIGHT
    }))
}

async fn list_scenarios() -> Json<Vec<scenarios::ScenarioMeta>> {
    Json(scenarios::list_scenarios())
}

async fn compare(
    Json(req): Json<CompareRequest>,
) -> Result<Json<CompareResponse>, (StatusCode, String)> {
    run_compare(req).map(Json)
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/scenarios", get(list_scenarios))
        .route("/api/compare", post(compare))
        .layer(CorsLayer::permissive());

    let addr = "127.0.0.1:3001";
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind 127.0.0.1:3001");
    println!("BlockPack API listening on http://{addr}");
    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn assert_valid_block(mp: &dag::Mempool, res: &types::BlockResult, limit: u32) {
        assert!(res.total_weight <= limit, "exceeded weight limit");
        let mut pos: HashMap<&str, usize> = HashMap::new();
        let mut fee_sum: u64 = 0;
        let mut weight_sum: u32 = 0;

        for (idx, id) in res.selected_txids.iter().enumerate() {
            assert!(pos.insert(id.as_str(), idx).is_none(), "duplicate txid: {id}");
            let tx = &mp.txs[id];
            fee_sum += tx.fee;
            weight_sum += tx.weight;
            for p in &tx.parents {
                if mp.txs.contains_key(p) {
                    let parent_idx = pos
                        .get(p.as_str())
                        .unwrap_or_else(|| panic!("parent {p} missing before child {id}"));
                    assert!(*parent_idx < idx, "parent {p} appeared after child {id}");
                }
            }
        }

        assert_eq!(fee_sum, res.total_fee, "fee sum mismatch");
        assert_eq!(weight_sum, res.total_weight, "weight sum mismatch");
    }

    #[test]
    fn greedy_misses_cpfp_under_tight_weight() {
        let raw = include_str!("../tests/fixtures/cpfp_tight_weight.json");
        let mp = dag::Mempool::from_json_str(raw.trim_start_matches('\u{feff}')).unwrap();
        let res = algo_greedy::build_block(&mp, 1_400);
        assert_valid_block(&mp, &res, 1_400);
        assert_eq!(res.total_fee, 14_000);
        assert!(!res.selected_txids.contains(&"child_high".to_string()));
    }

    #[test]
    fn ancestor_rescues_cpfp_and_beats_greedy() {
        let raw = include_str!("../tests/fixtures/cpfp_tight_weight.json");
        let mp = dag::Mempool::from_json_str(raw.trim_start_matches('\u{feff}')).unwrap();
        let greedy = algo_greedy::build_block(&mp, 1_400);
        let anc = algo_ancestor::build_block(&mp, 1_400);
        assert_valid_block(&mp, &anc, 1_400);
        assert_eq!(anc.total_fee, 50_100);
        assert!(anc.total_fee > greedy.total_fee);
        assert_eq!(anc.rescued_parents, vec!["parent_low".to_string()]);
    }

    #[test]
    fn ancestor_handles_diamond_dag_without_double_counting() {
        let raw = include_str!("../tests/fixtures/diamond_dag.json");
        let mp = dag::Mempool::from_json_str(raw.trim_start_matches('\u{feff}')).unwrap();
        let anc = algo_ancestor::build_block(&mp, 1_600);
        assert_valid_block(&mp, &anc, 1_600);
        assert_eq!(anc.selected_txids.len(), 4);
        assert_eq!(anc.total_fee, 7_100);
        assert_eq!(anc.total_weight, 1_600);
    }

    #[test]
    fn realistic_mempool_invariants_and_cpfp_gain() {
        let (meta, txs) = scenarios::load_scenario("realistic_mempool").unwrap();
        let mp = dag::Mempool::from_txs(txs);
        let g = algo_greedy::build_block(&mp, meta.default_weight_limit);
        let a = algo_ancestor::build_block(&mp, meta.default_weight_limit);
        assert_valid_block(&mp, &g, meta.default_weight_limit);
        assert_valid_block(&mp, &a, meta.default_weight_limit);
        assert!(a.total_fee > g.total_fee, "expected ancestor ({}) > greedy ({})", a.total_fee, g.total_fee);
        assert!(!a.rescued_parents.is_empty(), "expected CPFP rescued parents");
    }

    #[test]
    fn ancestor_pkg_respects_topo_order_no_dupes() {
        let raw = include_str!("../tests/fixtures/diamond_dag.json");
        let mp = dag::Mempool::from_json_str(raw.trim_start_matches('\u{feff}')).unwrap();
        let pkg = mp.unconfirmed_ancestor_pkg("D", &std::collections::HashSet::new());
        assert_eq!(pkg.len(), 4);
        assert_eq!(pkg[0], "A");
        assert_eq!(pkg[3], "D");
    }
}