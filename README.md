# BlockPack

**Bitcoin Block Template & CPFP Mempool Fee-Rate Visualizer** built with **Rust** (`axum`, `tokio`) and **React + TypeScript** (`vite`, `recharts`).

BlockPack models how Bitcoin miners pack transactions into a block under consensus weight limits and compares:

1. **Naive Greedy Assembly** - sorts individually eligible transactions by `fee / weight`. Misses Child-Pays-For-Parent (CPFP) packages under tight block space.
2. **Ancestor-Feerate (CPFP) Assembly** - evaluates unconfirmed ancestor packages dynamically with exact integer cross-multiplication (`u128`), avoids double-counting shared ancestors, and identifies low-fee parents rescued by high-fee children.

---

## Architecture

```mermaid
flowchart LR
    A["Mempool Scenarios / Fixtures"] --> B["Mempool DAG (Rust)"]
    B --> C["algo_greedy.rs"]
    B --> D["algo_ancestor.rs (CPFP)"]
    C & D --> E["Axum JSON API (127.0.0.1:3001)"]
    E --> F["React + TS Visualizer"]
```

---

## Key Bitcoin Mechanics Implemented

- **Block Weight Consensus Constants:** `MAX_BLOCK_WEIGHT = 4,000,000 WU`, reserving `4,000 WU` for header + tx count + coinbase (`USABLE_BLOCK_WEIGHT = 3,996,000 WU`).
- **Exact Feerate Comparison:** Uses `u128` cross-multiplication (`fee_a * weight_b` vs `fee_b * weight_a`) instead of floating-point division to prevent rounding drift.
- **No Double-Counting in DAGs:** Dynamically recomputes unconfirmed ancestor packages excluding already-included transactions, verified against a diamond DAG (`A -> B, C -> D`).
- **CPFP Rescue Detection:** Flags any ancestor whose individual feerate is strictly below the selected package feerate.
- **Invariant Testing:** `cargo test` verifies weight limits, zero duplicate txids, exact fee/weight sums, and strict parent-before-child topological ordering across all scenarios.

### Sample Result (`cpfp_tight_weight`, `1,400 WU` limit)

| Algorithm | Selected Txs | Total Fee | Result |
|---|---:|---:|---|
| Naive Greedy | `filler_b`, `filler_a` | `14,000 sats` | Misses `child_high` (`333.33 sat/vB`) |
| Ancestor-Feerate (CPFP) | `parent_low`, `child_high` | `50,100 sats` | **+36,100 sats (+257.86%)**, rescues `parent_low` |

---

## Run Locally

### 1. Rust Engine (`http://127.0.0.1:3001`)
```bash
cd engine
cargo test
cargo run
```

### 2. React Visualizer
```bash
cd web
npm install
npm run dev
```
Open the URL printed by Vite (default `http://localhost:5173`).

---

## Roadmap

- [ ] **v2:** Connect directly to a live `bitcoind` (`regtest`/`signet`) node via `getrawmempool` and compare against `getblocktemplate`.
- [ ] **v2:** Upgrade `algo_ancestor.rs` with incremental descendant updates (`mapModifiedTx` pattern) and benchmark against 5,000+ tx mempools.
- [ ] **v2:** Custom mempool JSON upload directly in the browser UI.

---

## Built While Preparing for Summer of Bitcoin 2027
Contributions, feedback, and technical reviews welcome.