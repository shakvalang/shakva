pub fn run_with_db<R>(f: impl FnOnce(&mut dyn ShkDb) -> R) -> R {
    let mut db = ShkDbImpl {
        storage: salsa::Storage::new(None),
    };
    f(&mut db)
}

#[salsa::db]
pub trait ShkDb: salsa::Database {}

#[salsa::db]
struct ShkDbImpl {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for ShkDbImpl {}

#[salsa::db]
impl ShkDb for ShkDbImpl {}
