import { useEffect, useMemo, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { Blocks, Layers, ShieldAlert, TrendingUp } from "lucide-react";
import type { CompareResponse, EnrichedTx, ScenarioMeta } from "./types";

const API_BASE = "http://127.0.0.1:3001";

type FilterMode = "all" | "rescued" | "ancestor_only" | "greedy_only";

function fmtSats(n: number): string {
  return n.toLocaleString("en-US");
}

function fmtWu(n: number): string {
  return n.toLocaleString("en-US");
}

export default function App() {
  const [scenarios, setScenarios] = useState<ScenarioMeta[]>([]);
  const [selectedId, setSelectedId] = useState<string>("realistic_mempool");
  const [weightLimit, setWeightLimit] = useState<number>(160000);
  const [data, setData] = useState<CompareResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [apiOnline, setApiOnline] = useState<boolean>(false);
  const [hoveredTx, setHoveredTx] = useState<EnrichedTx | null>(null);
  const [filter, setFilter] = useState<FilterMode>("all");

  useEffect(() => {
    fetch(`${API_BASE}/api/scenarios`)
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json() as Promise<ScenarioMeta[]>;
      })
      .then((list) => {
        setScenarios(list);
        setApiOnline(true);
        setError(null);
        const first = list.find((s) => s.id === "realistic_mempool") ?? list[0];
        if (first) {
          setSelectedId(first.id);
          setWeightLimit(first.default_weight_limit);
        }
      })
      .catch(() => {
        setApiOnline(false);
        setError(
          "Cannot reach Rust engine at http://127.0.0.1:3001. Run `cargo run` inside engine/ and refresh."
        );
      });
  }, []);

  useEffect(() => {
    if (!apiOnline || !selectedId) return;
    const controller = new AbortController();

    fetch(`${API_BASE}/api/compare`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ scenario: selectedId, weight_limit: weightLimit }),
      signal: controller.signal,
    })
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json() as Promise<CompareResponse>;
      })
      .then((payload) => {
        setData(payload);
        setError(null);
      })
      .catch((err: unknown) => {
        if (err instanceof DOMException && err.name === "AbortError") return;
        setError("Failed to run comparison against the Rust engine.");
      });

    return () => controller.abort();
  }, [apiOnline, selectedId, weightLimit]);

  const txMap = useMemo(() => {
    const map = new Map<string, EnrichedTx>();
    if (!data) return map;
    for (const tx of data.txs) map.set(tx.txid, tx);
    return map;
  }, [data]);

  const filteredTxs = useMemo(() => {
    if (!data) return [];
    return [...data.txs]
      .filter((tx) => {
        if (filter === "rescued") return tx.is_rescued_parent;
        if (filter === "ancestor_only") return tx.in_ancestor && !tx.in_greedy;
        if (filter === "greedy_only") return tx.in_greedy && !tx.in_ancestor;
        return true;
      })
      .sort((a, b) => b.sat_per_vb - a.sat_per_vb);
  }, [data, filter]);

  const sliderBounds = useMemo(() => {
    if (selectedId === "cpfp_tight_weight") return { min: 600, max: 3000, step: 100 };
    if (selectedId === "diamond_dag") return { min: 400, max: 2000, step: 100 };
    return { min: 20000, max: data ? data.mempool_total_weight : 300000, step: 4000 };
  }, [selectedId, data]);

  function handleSelectScenario(meta: ScenarioMeta) {
    setSelectedId(meta.id);
    setWeightLimit(meta.default_weight_limit);
    setHoveredTx(null);
    setFilter("all");
  }

  function tileClass(tx: EnrichedTx, mode: "greedy" | "ancestor"): string {
    if (tx.is_rescued_parent) return "rescued";
    if (mode === "ancestor" && !tx.in_greedy) return "anc-only";
    if (mode === "greedy" && !tx.in_ancestor) return "greedy-only";
    return "shared";
  }

  function tileWidthPct(tx: EnrichedTx, limit: number): string {
    const raw = (tx.weight / Math.max(limit, 1)) * 100;
    return `${Math.max(raw * 0.96, 1.2).toFixed(2)}%`;
  }

  return (
    <div className="app">
      <header className="header">
        <div className="brand">
          <div className="brand-icon">
            <Blocks size={22} />
          </div>
          <div>
            <h1>BlockPack</h1>
            <p>Bitcoin Block Template &amp; CPFP Mempool Fee-Rate Visualizer</p>
          </div>
        </div>
        <div className="status-badge">
          <span className={`dot ${apiOnline ? "" : "err"}`} />
          {apiOnline ? "Rust Engine · 127.0.0.1:3001" : "Engine Offline"}
        </div>
      </header>

      {error && <div className="error-box">{error}</div>}

      <section className="controls">
        <div>
          <div className="control-label">
            <span>Mempool Scenario</span>
            <span className="mono">{data ? `${data.mempool_tx_count} txs` : ""}</span>
          </div>
          <div className="scenario-row">
            {scenarios.map((s) => (
              <button
                key={s.id}
                className={`btn ${selectedId === s.id ? "active" : ""}`}
                onClick={() => handleSelectScenario(s)}
              >
                {s.name.split(" (")[0]}
              </button>
            ))}
          </div>
          <p className="scenario-desc">{data?.description ?? "Loading scenarios..."}</p>
        </div>

        <div>
          <div className="control-label">
            <span>Block Weight Limit</span>
            <span className="mono">{fmtWu(weightLimit)} WU</span>
          </div>
          <input
            className="slider"
            type="range"
            min={sliderBounds.min}
            max={sliderBounds.max}
            step={sliderBounds.step}
            value={Math.min(Math.max(weightLimit, sliderBounds.min), sliderBounds.max)}
            onChange={(e) => setWeightLimit(Number(e.target.value))}
          />
          <div className="slider-meta mono">
            <span>{fmtWu(sliderBounds.min)} WU</span>
            <span>{fmtWu(sliderBounds.max)} WU</span>
          </div>
        </div>
      </section>

      {data && (
        <>
          <section className="kpis">
            <div className="kpi">
              <div className="kpi-title">
                <Layers size={14} /> Ancestor (CPFP) Fee
              </div>
              <div className="kpi-value mono">{fmtSats(data.ancestor.total_fee)} sats</div>
              <div className="kpi-sub mono">
                {data.ancestor.selected_txids.length} txs · {data.ancestor.utilization_pct.toFixed(1)}% full
              </div>
            </div>

            <div className="kpi">
              <div className="kpi-title">
                <Layers size={14} /> Naive Greedy Fee
              </div>
              <div className="kpi-value mono">{fmtSats(data.greedy.total_fee)} sats</div>
              <div className="kpi-sub mono">
                {data.greedy.selected_txids.length} txs · {data.greedy.utilization_pct.toFixed(1)}% full
              </div>
            </div>

            <div className="kpi highlight">
              <div className="kpi-title">
                <TrendingUp size={14} /> Revenue Gain (CPFP vs Greedy)
              </div>
              <div className="kpi-value emerald mono">
                {data.delta_fee_sats >= 0 ? "+" : ""}
                {fmtSats(data.delta_fee_sats)} sats
              </div>
              <div className="kpi-sub mono">
                {data.delta_pct >= 0 ? "+" : ""}
                {data.delta_pct.toFixed(2)}% more miner revenue
              </div>
            </div>

            <div className="kpi">
              <div className="kpi-title">
                <ShieldAlert size={14} /> Rescued CPFP Parents
              </div>
              <div className="kpi-value amber mono">
                {data.ancestor.rescued_parents.length}
              </div>
              <div className="kpi-sub">
                Low-fee parents pulled in by high-fee children
              </div>
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <h2>Block Packing Comparison (tile width ∝ tx weight)</h2>
              <div className="legend">
                <span className="legend-item">
                  <span className="swatch" style={{ background: "#f59e0b" }} /> Rescued CPFP Parent
                </span>
                <span className="legend-item">
                  <span className="swatch" style={{ background: "#10b981" }} /> Ancestor Only
                </span>
                <span className="legend-item">
                  <span className="swatch" style={{ background: "#0284c7" }} /> Greedy Only
                </span>
                <span className="legend-item">
                  <span className="swatch" style={{ background: "#334155" }} /> In Both
                </span>
              </div>
            </div>

            <div className="block-row">
              <div className="block-meta">
                <strong>Ancestor-Feerate (CPFP)</strong>
                <span className="mono">
                  {fmtSats(data.ancestor.total_fee)} sats · {fmtWu(data.ancestor.total_weight)} /{" "}
                  {fmtWu(data.weight_limit)} WU
                </span>
              </div>
              <div className="block-strip">
                {data.ancestor.selected_txids.map((id) => {
                  const tx = txMap.get(id);
                  if (!tx) return null;
                  return (
                    <div
                      key={`a-${id}`}
                      className={`tx-tile ${tileClass(tx, "ancestor")}`}
                      style={{ width: tileWidthPct(tx, data.weight_limit) }}
                      title={`${tx.txid} | ${fmtSats(tx.fee)} sats | ${tx.weight} WU | ${tx.sat_per_vb} sat/vB`}
                      onMouseEnter={() => setHoveredTx(tx)}
                    />
                  );
                })}
              </div>
            </div>

            <div className="block-row">
              <div className="block-meta">
                <strong>Naive Greedy (no CPFP lookahead)</strong>
                <span className="mono">
                  {fmtSats(data.greedy.total_fee)} sats · {fmtWu(data.greedy.total_weight)} /{" "}
                  {fmtWu(data.weight_limit)} WU
                </span>
              </div>
              <div className="block-strip">
                {data.greedy.selected_txids.map((id) => {
                  const tx = txMap.get(id);
                  if (!tx) return null;
                  return (
                    <div
                      key={`g-${id}`}
                      className={`tx-tile ${tileClass(tx, "greedy")}`}
                      style={{ width: tileWidthPct(tx, data.weight_limit) }}
                      title={`${tx.txid} | ${fmtSats(tx.fee)} sats | ${tx.weight} WU | ${tx.sat_per_vb} sat/vB`}
                      onMouseEnter={() => setHoveredTx(tx)}
                    />
                  );
                })}
              </div>
            </div>

            <div className="inspector-bar mono">
              {hoveredTx ? (
                <>
                  <strong>{hoveredTx.txid}</strong>
                  <span>fee: {fmtSats(hoveredTx.fee)} sats</span>
                  <span>weight: {hoveredTx.weight} WU</span>
                  <span>rate: {hoveredTx.sat_per_vb.toFixed(2)} sat/vB</span>
                  <span>
                    parents: {hoveredTx.parents.length > 0 ? hoveredTx.parents.join(", ") : "none"}
                  </span>
                  {hoveredTx.is_rescued_parent && (
                    <span className="tag rescued">RESCUED CPFP PARENT</span>
                  )}
                </>
              ) : (
                <span>Hover any tile above to inspect its fee, weight, sat/vB, and parent chain.</span>
              )}
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <h2>Fee-Rate Bucket Distribution (tx count)</h2>
              <span className="kpi-sub">
                Notice how Ancestor intentionally pulls in low-fee parents (0–5 sat/vB) to unlock 100+ sat/vB children
              </span>
            </div>
            <div style={{ width: "100%", height: 280 }}>
              <ResponsiveContainer>
                <BarChart data={data.fee_buckets}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#1e293b" />
                  <XAxis dataKey="label" stroke="#8ea0bf" fontSize={12} />
                  <YAxis stroke="#8ea0bf" fontSize={12} allowDecimals={false} />
                  <Tooltip
                    contentStyle={{
                      backgroundColor: "#0f1623",
                      borderColor: "#202c44",
                      borderRadius: 8,
                      color: "#e6edf7",
                    }}
                  />
                  <Legend />
                  <Bar dataKey="mempool" name="Mempool" fill="#475569" radius={[4, 4, 0, 0]} />
                  <Bar dataKey="greedy" name="Greedy" fill="#38bdf8" radius={[4, 4, 0, 0]} />
                  <Bar dataKey="ancestor" name="Ancestor (CPFP)" fill="#10b981" radius={[4, 4, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </section>

          <section className="panel">
            <div className="panel-head">
              <h2>Transaction Inspector ({filteredTxs.length})</h2>
              <div className="filter-row">
                {(
                  [
                    ["all", "All"],
                    ["rescued", `Rescued CPFP (${data.ancestor.rescued_parents.length})`],
                    ["ancestor_only", "Ancestor Only"],
                    ["greedy_only", "Greedy Only"],
                  ] as const
                ).map(([key, label]) => (
                  <button
                    key={key}
                    className={`pill ${filter === key ? "active" : ""}`}
                    onClick={() => setFilter(key)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>txid</th>
                    <th>Fee (sats)</th>
                    <th>Weight (WU)</th>
                    <th>Rate (sat/vB)</th>
                    <th>Parents</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody className="mono">
                  {filteredTxs.slice(0, 120).map((tx) => (
                    <tr key={tx.txid}>
                      <td>{tx.txid}</td>
                      <td>{fmtSats(tx.fee)}</td>
                      <td>{tx.weight}</td>
                      <td>{tx.sat_per_vb.toFixed(2)}</td>
                      <td>{tx.parents.length > 0 ? tx.parents.join(", ") : "—"}</td>
                      <td>
                        {tx.is_rescued_parent && <span className="tag rescued">RESCUED</span>}
                        {tx.in_ancestor && <span className="tag anc">ANC</span>}
                        {tx.in_greedy && <span className="tag greedy">GRD</span>}
                        {!tx.in_ancestor && !tx.in_greedy && <span className="tag out">MEMPOOL</span>}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}
    </div>
  );
}