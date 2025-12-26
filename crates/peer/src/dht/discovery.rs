use libp2p::kad;

#[derive(Debug, Default)]
pub struct DiscoveryManager {
    active_query: Option<kad::QueryId>,
}

impl DiscoveryManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn query_completed(&mut self, query_id: &kad::QueryId) {
        if self.active_query.as_ref() == Some(query_id) {
            self.active_query = None;
        }
    }
}
