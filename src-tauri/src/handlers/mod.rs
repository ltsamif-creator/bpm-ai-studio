use crate::db::DatabasePool;

pub mod process;
pub mod kb;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabasePool,
    pub kb: kb::KnowledgeHandlers,
}
