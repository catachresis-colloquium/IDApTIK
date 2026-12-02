//! Ordered snapshot transfer on Burble's 8 KiB private admission lane.
use crate::{envelope::Role, error::NetError, lockstep::Resync};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

pub(crate) const TAG: &str = "net:resync-part-v1";
pub(crate) const CHUNK: usize = 3072;
pub(crate) const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct Part {
    event: String,
    role: Role,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) request: Option<u64>,
    total_bytes: usize,
    offset: usize,
    data: String,
}

impl Part {
    pub(crate) fn new(
        role: Role,
        bytes: &[u8],
        offset: usize,
        total_bytes: usize,
        request: Option<u64>,
    ) -> Self {
        Self {
            event: TAG.into(),
            role,
            total_bytes,
            offset,
            request,
            data: STANDARD.encode(bytes),
        }
    }
}

#[derive(Default)]
pub(crate) struct Assembly {
    total: Option<usize>,
    bytes: Vec<u8>,
}

impl Assembly {
    pub(crate) fn append(&mut self, part: Part, local: Role) -> Result<Option<Resync>, NetError> {
        let invalid = || NetError::Protocol("invalid private resync fragment".into());
        let total = part.total_bytes;
        if part.role == local
            || part.event != TAG
            || !(1..=LIMIT).contains(&total)
            || self.total.is_some_and(|previous| previous != total)
            || part.offset != self.bytes.len()
            || part.offset >= total
        {
            return Err(invalid());
        }
        let expected = CHUNK.min(total - part.offset);
        if part.data.len() != expected.div_ceil(3) * 4 {
            return Err(invalid());
        }
        let bytes = STANDARD.decode(part.data).map_err(|_| invalid())?;
        if bytes.len() != expected {
            return Err(invalid());
        }
        self.total = Some(total);
        self.bytes.extend(bytes);
        if self.bytes.len() != total {
            return Ok(None);
        }
        let resync: Resync = serde_json::from_slice(&self.bytes).map_err(|_| invalid())?;
        if resync.role != part.role || resync.event != crate::envelope::RESYNC_TAG {
            return Err(invalid());
        }
        Ok(Some(resync))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_out_of_order_duplicate_oversized_and_truncated_fragments() {
        let mut a = Assembly::default();
        let part =
            |offset, size, total| Part::new(Role::Hacker, &vec![0; size], offset, total, None);
        let role = Role::Infiltrator;
        assert!(a.append(part(CHUNK, 1, CHUNK + 1), role).is_err());
        assert!(a.append(part(0, CHUNK, LIMIT + 1), role).is_err());
        assert!(a.append(part(0, 2, CHUNK + 1), role).is_err());
        assert!(a.append(part(0, CHUNK, CHUNK + 1), role).unwrap().is_none());
        assert!(a.append(part(0, CHUNK, CHUNK + 1), role).is_err());
        assert!(a.append(part(CHUNK, 1, CHUNK + 2), role).is_err());
    }
}
