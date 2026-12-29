//! A barrier on the ordered document socket. Request IDs are local to one connection.
use crate::Error;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
pub const REQUEST: u8 = 6;
pub const ACK: u8 = 7;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlushRequest {
    pub request_id: u32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlushResult {
    Stored,
    CausalGap,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlushAck {
    pub request_id: u32,
    pub result: FlushResult,
}
impl FlushRequest {
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() != 5 || bytes[0] != REQUEST {
            return Err(Error::Invalid);
        }
        let request_id = u32::from_be_bytes(bytes[1..5].try_into().map_err(|_| Error::Invalid)?);
        if request_id == 0 {
            return Err(Error::Invalid);
        }
        Ok(Self { request_id })
    }
}
impl FlushAck {
    pub fn encode(self) -> Vec<u8> {
        let mut bytes = vec![ACK];
        bytes.extend_from_slice(&self.request_id.to_be_bytes());
        bytes.push(match self.result {
            FlushResult::Stored => 0,
            FlushResult::CausalGap => 1,
        });
        bytes
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_ids_and_failures_are_distinct() {
        assert!(FlushRequest::decode(&[6, 0, 0, 0, 0]).is_err());
        assert!(FlushRequest::decode(&[6, 0, 0, 1]).is_err());
        let request = FlushRequest::decode(&[6, 1, 2, 3, 4]).unwrap();
        assert_eq!(request.request_id, 0x01020304);
        assert_eq!(
            FlushAck {
                request_id: request.request_id,
                result: FlushResult::CausalGap
            }
            .encode(),
            [7, 1, 2, 3, 4, 1]
        );
    }
}
