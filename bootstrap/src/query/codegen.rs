use super::{Boolean, Integer, Output, Scalar, Statement, StrValue, Value};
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
            Value::Bool(test) => self.boolean(test),
            Value::Int(n) => self.integer(n),
            Value::Str(text) => string(text),
            Value::Scalar(scalar) => self.scalar(scalar),
        }
    }

    fn scalar(&mut self, scalar: &Scalar) -> String {
        match scalar {
            Scalar::Local(id) => format!("v{id}"),
            Scalar::At(text, pos) => {
                let text = string(text);
                let pos = self.integer(pos);
                format!("scalar_at({text}, {pos})")
            }
        }
    }

    fn boolean(&mut self, test: &Boolean) -> String {
        match test {
            Boolean::Local(id) => format!("v{id}"),
            Boolean::AsciiDigit(text) => format!("is_ascii_digit({})", string(text)),
            Boolean::Less(lhs, rhs) => {
                let left = self.integer(lhs);
                let right = self.integer(rhs);
                format!("({left} < {right})")
            }
        }
    }

    fn bind_scalar(&mut self, binding: Option<usize>, temp: usize) {
        if let Some(id) = binding {
            writeln!(self.source, "shk_str v{id} = t{temp};").unwrap();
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
                            Value::Bool(_) => "int ",
                            Value::Int(_) => "int64_t ",
                            Value::Str(_) | Value::Scalar(_) => "shk_str ",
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
                Statement::Break => self.source.push_str("break;\n"),
                Statement::Loop(body) => {
                    self.source.push_str("for (;;) {\n");
                    self.block(body);
                    self.source.push_str("}\n");
                }
                Statement::MatchScalar {
                    scalar,
                    eof,
                    guarded,
                    fallback,
                } => {
                    let value = self.scalar(scalar);
                    let temp = self.next_temp;
                    self.next_temp += 1;
                    writeln!(self.source, "shk_str t{temp} = {value};").unwrap();
                    writeln!(self.source, "if (t{temp}.data == NULL) {{").unwrap();
                    self.block(eof);
                    self.source.push_str("} else {\n");
                    // Later guards can trap, so evaluate each only after the previous one fails.
                    for (test, arm) in guarded {
                        self.bind_scalar(arm.binding, temp);
                        let condition = self.boolean(test);
                        writeln!(self.source, "if ({condition}) {{").unwrap();
                        self.block(&arm.body);
                        self.source.push_str("} else {\n");
                    }
                    self.bind_scalar(fallback.binding, temp);
                    self.block(&fallback.body);
                    for _ in 0..=guarded.len() {
                        self.source.push_str("}\n");
                    }
                }
                Statement::While(test, body) => {
                    // Temporaries in the condition must be recomputed on every iteration.
                    self.source.push_str("for (;;) {\n");
                    let condition = self.boolean(test);
                    writeln!(self.source, "if (!{condition}) break;").unwrap();
                    self.block(body);
                    self.source.push_str("}\n");
                }
            }
        }
    }
}
