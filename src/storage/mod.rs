//! Storage backends for SLIM-CHAIN

pub mod rocks;

use anyhow::Result;

use crate::core::types::{Hash, BlockHeight};
use crate::core::block::Block;
use crate::core::transaction::Transaction;

/// Storage trait for blockchain data
pub trait Storage: Send + Sync {
    /// Store a block
    fn put_block(&self, block: &Block) -> Result<()>;

    /// Get block by height
    fn get_block_by_height(&self, height: BlockHeight) -> Result<Option<Block>>;

    /// Get block by hash
    fn get_block_by_hash(&self, hash: &Hash) -> Result<Option<Block>>;

    /// Get latest block
    fn get_latest_block(&self) -> Result<Option<Block>>;

    /// Store a transaction
    fn put_transaction(&self, tx: &Transaction) -> Result<()>;

    /// Get transaction by tx hash
    fn get_transaction(&self, tx_hash: &Hash) -> Result<Option<Transaction>>;

    /// Get transaction by data hash
    fn get_transaction_by_data_hash(&self, data_hash: &Hash) -> Result<Option<Transaction>>;

    /// Get block height containing a transaction
    fn get_tx_block_height(&self, tx_hash: &Hash) -> Result<Option<BlockHeight>>;
}
