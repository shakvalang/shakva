pub fn run_with_db<R>(f: impl Fn(&mut dyn ShkDb) -> R) -> R {
    todo!()
}

pub trait ShkDb: salsa::Database {}

#[salsa::db]
struct ShkDbImpl {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for ShkDbImpl {}
