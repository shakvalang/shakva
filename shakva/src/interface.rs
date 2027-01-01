pub fn run_with_db<R>(mut f: impl FnMut(&mut dyn ShkDb) -> R) -> R {
    let mut db = ShkDbImpl {
        storage: salsa::Storage::new(None),
    };
    f(&mut db)
}

pub trait ShkDb: salsa::Database {}

#[salsa::db]
struct ShkDbImpl {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for ShkDbImpl {}

impl ShkDb for ShkDbImpl {}
