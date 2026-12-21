use super::{Integer, Output, Statement, StrValue, Value};
use std::fmt::Write;

pub(crate) fn codegen_package(program: &[Statement]) -> String {
    let mut generator = Generator {
        source: include_str!("runtime.c").into(),
        next_temp: 0,
    };
    generator.source.push_str("int main(void) {\n");
    generator.block(program);
    generator.source.push_str("return 0;\n}\n");
    generator.source
}

struct Generator {
    source: String,
    next_temp: usize,
}

fn string(value: &StrValue) -> String {
    match value {
        StrValue::Local(id) => format!("v{id}"),
        StrValue::Literal(text) => {
            // Fixed-width octal escapes preserve UTF-8 bytes and embedded NULs
            // independently of the C compiler's source character set.
            let mut literal = String::from("(shk_str){\"");
            for byte in text.bytes() {
                write!(literal, "\\{byte:03o}").unwrap();
            }
            write!(literal, "\", {}}}", text.len()).unwrap();
            literal
        }
    }
}

impl Generator {
    fn value(&mut self, value: &Value) -> String {
        match value {
            Value::Int(n) => self.integer(n),
            Value::Str(text) => string(text),
        }
    }

    fn integer(&mut self, value: &Integer) -> String {
        match value {
            Integer::ByteLen(text) => format!("({}).len", string(text)),
            Integer::Literal(n) => format!("INT64_C({n})"),
            Integer::Local(id) => format!("v{id}"),
            Integer::Add(lhs, rhs) => {
                // C does not sequence function arguments. Emit each checked sum separately.
                let left = self.integer(lhs);
                let right = self.integer(rhs);
                let temp = format!("t{}", self.next_temp);
                self.next_temp += 1;
                writeln!(
                    self.source,
                    "int64_t {temp} = checked_add({left}, {right});"
                )
                .unwrap();
                temp
            }
        }
    }

    fn block(&mut self, program: &[Statement]) {
        for stmt in program {
            match stmt {
                Statement::Discard(value) => {
                    // Checked arithmetic can still fail when its result is discarded.
                    let rhs = self.value(value);
                    writeln!(self.source, "(void){rhs};").unwrap();
                }
                Statement::Bind(id, value) | Statement::Assign(id, value) => {
                    let rhs = self.value(value);
                    if matches!(stmt, Statement::Bind(..)) {
                        self.source.push_str(match value {
                            Value::Int(_) => "int64_t ",
                            Value::Str(_) => "shk_str ",
                        });
                    }
                    writeln!(self.source, "v{id} = {rhs};").unwrap();
                }
                Statement::Print(output, value) => {
                    let arg = self.integer(value);
                    let suffix = match output {
                        Output::Print => "",
                        Output::Println => "\\n",
                    };
                    writeln!(self.source, r#"printf("%" PRId64 "{suffix}", {arg});"#).unwrap();
                }
                Statement::While(lhs, rhs, body) => {
                    // Temporaries in the condition must be recomputed on every iteration.
                    self.source.push_str("for (;;) {\n");
                    let left = self.integer(lhs);
                    let right = self.integer(rhs);
                    writeln!(self.source, "if (!({left} < {right})) break;").unwrap();
                    self.block(body);
                    self.source.push_str("}\n");
                }
            }
        }
    }
}
