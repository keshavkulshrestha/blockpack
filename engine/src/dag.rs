use std::collections::{HashMap, HashSet};
use crate::types::Tx;

#[derive(Debug, Clone)]
pub struct Mempool {
    pub txs: HashMap<String, Tx>,
    pub children: HashMap<String, Vec<String>>,
}

impl Mempool {
    pub fn from_txs(list: Vec<Tx>) -> Self {
        let mut txs = HashMap::with_capacity(list.len());
        let mut children: HashMap<String, Vec<String>> = HashMap::new();

        for tx in list {
            for p in &tx.parents {
                children.entry(p.clone()).or_default().push(tx.txid.clone());
            }
            txs.insert(tx.txid.clone(), tx);
        }

        Self { txs, children }
    }

    pub fn from_json_str(s: &str) -> Result<Self, serde_json::Error> {
        let list: Vec<Tx> = serde_json::from_str(s)?;
        Ok(Self::from_txs(list))
    }

    /// Returns `txid` plus all its ancestors not yet in `included`,
    /// ordered topologically (parents before children) with no duplicates.
    pub fn unconfirmed_ancestor_pkg(
        &self,
        txid: &str,
        included: &HashSet<String>,
    ) -> Vec<String> {
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        self.dfs_ancestors(txid, included, &mut visited, &mut order);
        order
    }

    fn dfs_ancestors(
        &self,
        txid: &str,
        included: &HashSet<String>,
        visited: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) {
        if included.contains(txid) || visited.contains(txid) {
            return;
        }
        let Some(tx) = self.txs.get(txid) else {
            return; // Ignore confirmed/external parent refs
        };
        visited.insert(txid.to_string());
        for parent in &tx.parents {
            self.dfs_ancestors(parent, included, visited, order);
        }
        order.push(txid.to_string());
    }
}
