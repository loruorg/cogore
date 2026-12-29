//! A 30-second Redis lease and a SQL fence for each document actor.
use crate::Error;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const LEASE_SECONDS: u64 = 30;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Owner {
    pub instance: Uuid,
    pub epoch: Uuid,
    pub url: Option<String>,
}
impl Owner {
    pub fn value(&self) -> Result<String, Error> {
        serde_json::to_string(self).map_err(|_| Error::Storage)
    }
}
#[derive(Clone)]
pub struct Affinity {
    pub instance: Uuid,
    pub url: Option<String>,
    pub peers: Vec<String>,
    pub namespace: String,
    pub redis: cogore_common::redis_conn::Redis,
}
impl Affinity {
    pub fn key(&self, doc: &str) -> String {
        format!("{}:ydoc:owner:{doc}", self.namespace)
    }
    pub async fn claim(&self, doc: &str) -> Result<Owner, Error> {
        let owner = Owner {
            instance: self.instance,
            epoch: Uuid::now_v7(),
            url: self.url.clone(),
        };
        let value: String = redis::Script::new("local v=redis.call('GET',KEYS[1]);if v then return v end;redis.call('SET',KEYS[1],ARGV[1],'EX',ARGV[2]);return ARGV[1]")
            .key(self.key(doc)).arg(owner.value()?).arg(LEASE_SECONDS)
            .invoke_async(&mut self.redis.clone()).await.map_err(|_| Error::Storage)?;
        serde_json::from_str(&value).map_err(|_| Error::Storage)
    }
    pub async fn check(&self, doc: &str, owner: &Owner, renew: bool) -> Result<(), Error> {
        let ok: bool = redis::Script::new("if redis.call('GET',KEYS[1])~=ARGV[1] then return 0 end;if ARGV[2]=='1' then redis.call('EXPIRE',KEYS[1],ARGV[3]) end;return 1")
            .key(self.key(doc)).arg(owner.value()?).arg(if renew {1} else {0}).arg(LEASE_SECONDS)
            .invoke_async(&mut self.redis.clone()).await.map_err(|_| Error::Storage)?;
        if ok { Ok(()) } else { Err(Error::Ownership) }
    }
    pub async fn release(&self, doc: &str, owner: &Owner) -> Result<(), Error> {
        let _: i64 = redis::Script::new("if redis.call('GET',KEYS[1])==ARGV[1] then return redis.call('DEL',KEYS[1]) end;return 0")
            .key(self.key(doc)).arg(owner.value()?).invoke_async(&mut self.redis.clone()).await.map_err(|_| Error::Storage)?;
        Ok(())
    }
}
