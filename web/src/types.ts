export interface ScenarioMeta {
  id: string;
  name: string;
  description: string;
  default_weight_limit: number;
  tx_count: number;
}

export interface BlockResult {
  algorithm: string;
  selected_txids: string[];
  total_fee: number;
  total_weight: number;
  usable_weight: number;
  utilization_pct: number;
  rescued_parents: string[];
}

export interface EnrichedTx {
  txid: string;
  fee: number;
  weight: number;
  sat_per_vb: number;
  parents: string[];
  children_count: number;
  in_greedy: boolean;
  in_ancestor: boolean;
  is_rescued_parent: boolean;
}

export interface FeeBucket {
  label: string;
  mempool: number;
  greedy: number;
  ancestor: number;
}

export interface CompareResponse {
  scenario: string;
  scenario_name: string;
  description: string;
  weight_limit: number;
  max_block_weight: number;
  coinbase_reserve_weight: number;
  mempool_tx_count: number;
  mempool_total_fee: number;
  mempool_total_weight: number;
  greedy: BlockResult;
  ancestor: BlockResult;
  delta_fee_sats: number;
  delta_pct: number;
  txs: EnrichedTx[];
  fee_buckets: FeeBucket[];
}