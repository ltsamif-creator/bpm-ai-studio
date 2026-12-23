use crate::db::DatabasePool;

pub mod process;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabasePool,
}
