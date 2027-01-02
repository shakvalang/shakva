use std::io::{Write, stdin, stdout};

use crate::interface::run_with_db;

pub(super) fn run_repl() {
    let input = stdin();
    let mut buf = String::new();

    run_with_db(|db| {
        loop {
            print!("🌊>>> ");
            stdout().flush().unwrap();
            buf.clear();

            let bytes_read = input.read_line(&mut buf).unwrap();
            if bytes_read == 0 {
                break;
            }
            print!("{}", buf);
        }
    });
}
