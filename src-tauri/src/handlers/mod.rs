use crate::db::DatabasePool;

pub mod idef0;
pub mod kb;
pub mod process;
pub mod settings;
pub mod templates;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabasePool,
    pub kb: kb::KnowledgeHandlers,
}
