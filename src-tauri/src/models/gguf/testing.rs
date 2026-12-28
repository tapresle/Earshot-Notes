pub(crate) struct ShapeSpec {
    pub architecture: &'static str,
    pub context_length: Option<u64>,
    pub block_count: u64,
    pub head_count: u64,
    pub head_count_kv: Option<HeadCountKvSpec>,
    pub embedding_length: u64,
    pub key_length: Option<u64>,
    pub value_length: Option<u64>,
}

pub(crate) enum HeadCountKvSpec {
    Scalar(u64),
    PerLayer(Vec<u64>),
}

pub(crate) fn header_bytes(spec: &ShapeSpec) -> Vec<u8> {
    raw_header_with_tokenizer(&entries_for(spec), 2, usize::MAX)
}

pub(crate) fn header_bytes_split(spec: &ShapeSpec) -> Vec<u8> {
    raw_header_with_tokenizer(&entries_for(spec), 2, 2)
}
fn entries_for(spec: &ShapeSpec) -> Vec<(String, u32, Vec<u8>)> {
    let arch = spec.architecture;
    let mut entries: Vec<(String, u32, Vec<u8>)> = vec![
        ("general.architecture".to_owned(), 8, string_payload(arch)),
        (
            "general.name".to_owned(),
            8,
            string_payload("synthetic model"),
        ),
    ];
    if let Some(context_length) = spec.context_length {
        entries.push((
            format!("{arch}.context_length"),
            4,
            u32_payload(u32::try_from(context_length).expect("fits in u32")),
        ));
    }
    entries.push((
        format!("{arch}.block_count"),
        4,
        u32_payload(u32::try_from(spec.block_count).expect("fits in u32")),
    ));
    entries.push((
        format!("{arch}.attention.head_count"),
        4,
        u32_payload(u32::try_from(spec.head_count).expect("fits in u32")),
    ));
    if let Some(kv) = &spec.head_count_kv {
        match kv {
            HeadCountKvSpec::Scalar(heads) => entries.push((
                format!("{arch}.attention.head_count_kv"),
                4,
                u32_payload(u32::try_from(*heads).expect("fits in u32")),
            )),
            HeadCountKvSpec::PerLayer(heads) => {
                let mut payload = Vec::new();
                payload.extend_from_slice(&4u32.to_le_bytes());
                payload.extend_from_slice(&(heads.len() as u64).to_le_bytes());
                for head in heads {
                    payload.extend_from_slice(
                        &u32::try_from(*head).expect("fits in u32").to_le_bytes(),
                    );
                }
                entries.push((format!("{arch}.attention.head_count_kv"), 9, payload));
            }
        }
    }
    entries.push((
        format!("{arch}.embedding_length"),
        4,
        u32_payload(u32::try_from(spec.embedding_length).expect("fits in u32")),
    ));
    if let Some(key_length) = spec.key_length {
        entries.push((
            format!("{arch}.attention.key_length"),
            4,
            u32_payload(u32::try_from(key_length).expect("fits in u32")),
        ));
    }
    if let Some(value_length) = spec.value_length {
        entries.push((
            format!("{arch}.attention.value_length"),
            4,
            u32_payload(u32::try_from(value_length).expect("fits in u32")),
        ));
    }
    entries
}

pub(crate) fn raw_header(entries: &[(String, u32, Vec<u8>)], version: u32) -> Vec<u8> {
    raw_header_with_tokenizer(entries, version, usize::MAX)
}

fn raw_header_with_tokenizer(
    entries: &[(String, u32, Vec<u8>)],
    version: u32,
    tokenizer_index: usize,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"GGUF");
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u64 + 1).to_le_bytes());
    for (index, (key, value_type, payload)) in entries.iter().enumerate() {
        if index == tokenizer_index {
            push_tokenizer_entry(&mut bytes);
        }
        push_string(&mut bytes, key);
        bytes.extend_from_slice(&value_type.to_le_bytes());
        bytes.extend_from_slice(payload);
    }
    if tokenizer_index >= entries.len() {
        push_tokenizer_entry(&mut bytes);
    }
    bytes.extend_from_slice(b"trailing bytes after the tokenizer entry");
    bytes
}

fn push_tokenizer_entry(bytes: &mut Vec<u8>) {
    push_string(bytes, "tokenizer.ggml.tokens");
    bytes.extend_from_slice(&9u32.to_le_bytes());
    bytes.extend_from_slice(&8u32.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    push_string(bytes, "x");
}

pub(crate) fn array_header(item_type: u32, count: u64) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&item_type.to_le_bytes());
    payload.extend_from_slice(&count.to_le_bytes());
    payload
}

pub(crate) fn string_payload(text: &str) -> Vec<u8> {
    let mut payload = Vec::new();
    push_string(&mut payload, text);
    payload
}

pub(crate) fn u32_payload(value: u32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

pub(crate) fn u64_payload(value: u64) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

fn push_string(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

impl ShapeSpec {
    pub(crate) fn base() -> Self {
        Self {
            architecture: "llama",
            context_length: Some(262_144),
            block_count: 2,
            head_count: 4,
            head_count_kv: Some(HeadCountKvSpec::Scalar(2)),
            embedding_length: 1024,
            key_length: None,
            value_length: None,
        }
    }

    pub(crate) fn with_context(mut self, context_length: Option<u64>) -> Self {
        self.context_length = context_length;
        self
    }

    pub(crate) fn with_kv(mut self, head_count_kv: Option<HeadCountKvSpec>) -> Self {
        self.head_count_kv = head_count_kv;
        self
    }
}
