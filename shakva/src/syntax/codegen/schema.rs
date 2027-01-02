pub struct Schema {
    pub tokens: Vec<SchemaToken>,
}

pub struct SchemaToken {
    pub name: String,
    pub text: Option<String>,
}
