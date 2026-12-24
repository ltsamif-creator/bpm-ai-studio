use crate::db::DatabasePool;

pub mod process;
pub mod kb;
pub mod idef0;
pub mod templates;
pub mod settings;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabasePool,
    pub kb: kb::KnowledgeHandlers,
}
