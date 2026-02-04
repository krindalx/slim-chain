//! RocksDB storage backend

use std::path::Path;
use anyhow::{Result, anyhow};
use rocksdb::{DB, Options, ColumnFamilyDescriptor};

use super::Storage;
use crate::core::types::{Hash, BlockHeight, hash_to_hex};
use crate::core::block::Block;
use crate::core::transaction::Transaction;

/// Column family names
const CF_BLOCKS: &str = "blocks";
const CF_BLOCKS_BY_HEIGHT: &str = "blocks_by_height";
const CF_TRANSACTIONS: &str = "transactions";
const CF_TX_BY_DATA_HASH: &str = "tx_by_data_hash";
const CF_TX_BLOCK_HEIGHT: &str = "tx_block_height";
const CF_META: &str = "meta";

/// RocksDB storage implementation
pub struct RocksStorage {
    db: DB,
}

impl RocksStorage {
    /// Create new RocksDB storage
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let mut opts = Options::default();
        opts.create_if_missing(true);
        opts.create_missing_column_families(true);

        let cfs = vec![
            ColumnFamilyDescriptor::new(CF_BLOCKS, Options::default()),
            ColumnFamilyDescriptor::new(CF_BLOCKS_BY_HEIGHT, Options::default()),
            ColumnFamilyDescriptor::new(CF_TRANSACTIONS, Options::default()),
            ColumnFamilyDescriptor::new(CF_TX_BY_DATA_HASH, Options::default()),
            ColumnFamilyDescriptor::new(CF_TX_BLOCK_HEIGHT, Options::default()),
            ColumnFamilyDescriptor::new(CF_META, Options::default()),
        ];

        let db = DB::open_cf_descriptors(&opts, path, cfs)?;

        Ok(Self { db })
    }
}

impl Storage for RocksStorage {
    fn put_block(&self, block: &Block) -> Result<()> {
        let cf_blocks = self.db.cf_handle(CF_BLOCKS).ok_or(anyhow!("CF not found"))?;
        let cf_by_height = self.db.cf_handle(CF_BLOCKS_BY_HEIGHT).ok_or(anyhow!("CF not found"))?;
        let cf_meta = self.db.cf_handle(CF_META).ok_or(anyhow!("CF not found"))?;
        let cf_tx_height = self.db.cf_handle(CF_TX_BLOCK_HEIGHT).ok_or(anyhow!("CF not found"))?;

        let hash = block.hash();
        let height = block.header.height;
        let block_bytes = block.to_bytes();

        // Store block by hash
        self.db.put_cf(cf_blocks, hash, &block_bytes)?;

        // Store block hash by height
        self.db.put_cf(cf_by_height, height.to_le_bytes(), hash)?;

        // Update latest height
        self.db.put_cf(cf_meta, b"latest_height", height.to_le_bytes())?;

        // Store tx -> block height mapping
        for tx in &block.transactions {
            self.db.put_cf(cf_tx_height, tx.tx_hash, height.to_le_bytes())?;
        }

        Ok(())
    }

    fn get_block_by_height(&self, height: BlockHeight) -> Result<Option<Block>> {
        let cf_by_height = self.db.cf_handle(CF_BLOCKS_BY_HEIGHT).ok_or(anyhow!("CF not found"))?;
        let cf_blocks = self.db.cf_handle(CF_BLOCKS).ok_or(anyhow!("CF not found"))?;

        // Get block hash by height
        let hash = match self.db.get_cf(cf_by_height, height.to_le_bytes())? {
            Some(h) => h,
            None => return Ok(None),
        };

        // Get block by hash
        let block_bytes = match self.db.get_cf(cf_blocks, &hash)? {
            Some(b) => b,
            None => return Ok(None),
        };

        Ok(Block::from_bytes(&block_bytes))
    }

    fn get_block_by_hash(&self, hash: &Hash) -> Result<Option<Block>> {
        let cf_blocks = self.db.cf_handle(CF_BLOCKS).ok_or(anyhow!("CF not found"))?;

        let block_bytes = match self.db.get_cf(cf_blocks, hash)? {
            Some(b) => b,
            None => return Ok(None),
        };

        Ok(Block::from_bytes(&block_bytes))
    }

    fn get_latest_block(&self) -> Result<Option<Block>> {
        let cf_meta = self.db.cf_handle(CF_META).ok_or(anyhow!("CF not found"))?;

        let height_bytes = match self.db.get_cf(cf_meta, b"latest_height")? {
            Some(h) => h,
            None => return Ok(None),
        };

        let height = BlockHeight::from_le_bytes(height_bytes.try_into().map_err(|_| anyhow!("Invalid height"))?);
        self.get_block_by_height(height)
    }

    fn put_transaction(&self, tx: &Transaction) -> Result<()> {
        let cf_tx = self.db.cf_handle(CF_TRANSACTIONS).ok_or(anyhow!("CF not found"))?;
        let cf_by_data = self.db.cf_handle(CF_TX_BY_DATA_HASH).ok_or(anyhow!("CF not found"))?;

        let tx_bytes = tx.to_bytes();

        // Store by tx hash
        self.db.put_cf(cf_tx, tx.tx_hash, &tx_bytes)?;

        // Index by data hash
        self.db.put_cf(cf_by_data, tx.data_hash, tx.tx_hash)?;

        Ok(())
    }

    fn get_transaction(&self, tx_hash: &Hash) -> Result<Option<Transaction>> {
        let cf_tx = self.db.cf_handle(CF_TRANSACTIONS).ok_or(anyhow!("CF not found"))?;

        let tx_bytes = match self.db.get_cf(cf_tx, tx_hash)? {
            Some(b) => b,
            None => return Ok(None),
        };

        Ok(Transaction::from_bytes(&tx_bytes))
    }

    fn get_transaction_by_data_hash(&self, data_hash: &Hash) -> Result<Option<Transaction>> {
        let cf_by_data = self.db.cf_handle(CF_TX_BY_DATA_HASH).ok_or(anyhow!("CF not found"))?;

        // Get tx hash from data hash index
        let tx_hash = match self.db.get_cf(cf_by_data, data_hash)? {
            Some(h) => h,
            None => return Ok(None),
        };

        let tx_hash: Hash = tx_hash.try_into().map_err(|_| anyhow!("Invalid hash"))?;
        self.get_transaction(&tx_hash)
    }

    fn get_tx_block_height(&self, tx_hash: &Hash) -> Result<Option<BlockHeight>> {
        let cf_tx_height = self.db.cf_handle(CF_TX_BLOCK_HEIGHT).ok_or(anyhow!("CF not found"))?;

        let height_bytes = match self.db.get_cf(cf_tx_height, tx_hash)? {
            Some(h) => h,
            None => return Ok(None),
        };

        let height = BlockHeight::from_le_bytes(
            height_bytes.try_into().map_err(|_| anyhow!("Invalid height"))?
        );

        Ok(Some(height))
    }
}
