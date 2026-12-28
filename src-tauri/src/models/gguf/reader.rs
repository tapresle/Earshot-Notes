use super::GgufError;

pub(super) const TEXT_TYPE: u32 = 8;
pub(super) const ARRAY_TYPE: u32 = 9;
const MAX_ARRAY_DEPTH: usize = 4;

pub(super) enum Value {
    Unsigned(u64),
    Signed(i64),
    Float,
    Bool,
    Text(String),
}

pub(super) fn is_integer_type(value_type: u32) -> bool {
    matches!(value_type, 0 | 1 | 2 | 3 | 4 | 5 | 10 | 11)
}

impl Value {
    pub(super) fn positive_int(&self) -> Option<u64> {
        match self {
            Self::Unsigned(value) if *value > 0 => Some(*value),
            Self::Signed(value) if *value > 0 => Some(u64::try_from(*value).ok()?),
            _ => None,
        }
    }
}

pub(super) struct Reader<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) offset: usize,
}

impl Reader<'_> {
    pub(super) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    pub(super) fn take(&mut self, length: usize) -> Result<&[u8], GgufError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or(GgufError::Truncated)?;
        if end > self.bytes.len() {
            return Err(GgufError::Truncated);
        }
        let slice = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    fn skip(&mut self, length: usize) -> Result<(), GgufError> {
        self.take(length)?;
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, GgufError> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Result<i8, GgufError> {
        Ok(i8::from_le_bytes([self.u8()?]))
    }

    fn u16(&mut self) -> Result<u16, GgufError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }

    fn i16(&mut self) -> Result<i16, GgufError> {
        Ok(i16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }

    pub(super) fn u32(&mut self) -> Result<u32, GgufError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn i32(&mut self) -> Result<i32, GgufError> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    pub(super) fn u64(&mut self) -> Result<u64, GgufError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn i64(&mut self) -> Result<i64, GgufError> {
        Ok(i64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn f32(&mut self) -> Result<f32, GgufError> {
        Ok(f32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn f64(&mut self) -> Result<f64, GgufError> {
        Ok(f64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    pub(super) fn string(&mut self) -> Result<String, GgufError> {
        let length = usize::try_from(self.u64()?).map_err(|_| GgufError::Truncated)?;
        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }
}

pub(super) fn read_value(
    reader: &mut Reader<'_>,
    value_type: u32,
    label: &str,
) -> Result<Value, GgufError> {
    match value_type {
        0 => Ok(Value::Unsigned(u64::from(reader.u8()?))),
        1 => Ok(Value::Signed(i64::from(reader.i8()?))),
        2 => Ok(Value::Unsigned(u64::from(reader.u16()?))),
        3 => Ok(Value::Signed(i64::from(reader.i16()?))),
        4 => Ok(Value::Unsigned(u64::from(reader.u32()?))),
        5 => Ok(Value::Signed(i64::from(reader.i32()?))),
        6 => {
            let _ = reader.f32()?;
            Ok(Value::Float)
        }
        7 => {
            let _ = reader.take(1)?;
            Ok(Value::Bool)
        }
        TEXT_TYPE => Ok(Value::Text(reader.string()?)),
        ARRAY_TYPE => Err(GgufError::Malformed(
            label.to_owned(),
            "expected a scalar value".to_owned(),
        )),
        10 => Ok(Value::Unsigned(reader.u64()?)),
        11 => Ok(Value::Signed(reader.i64()?)),
        12 => {
            let _ = reader.f64()?;
            Ok(Value::Float)
        }
        other => Err(GgufError::UnknownValueType(other)),
    }
}

pub(super) fn skip_value(
    reader: &mut Reader<'_>,
    value_type: u32,
    depth: usize,
) -> Result<(), GgufError> {
    match value_type {
        0 | 1 | 7 => reader.skip(1),
        2 | 3 => reader.skip(2),
        4..=6 => reader.skip(4),
        10..=12 => reader.skip(8),
        TEXT_TYPE => {
            let length = usize::try_from(reader.u64()?).map_err(|_| GgufError::Truncated)?;
            reader.skip(length)
        }
        ARRAY_TYPE => {
            if depth >= MAX_ARRAY_DEPTH {
                return Err(GgufError::Malformed(
                    "GGUF metadata".to_owned(),
                    format!("array nesting exceeds {MAX_ARRAY_DEPTH} levels"),
                ));
            }
            let item_type = reader.u32()?;
            let count = reader.u64()?;
            if count > reader.remaining() as u64 {
                return Err(GgufError::Truncated);
            }
            for _ in 0..count {
                skip_value(reader, item_type, depth + 1)?;
            }
            Ok(())
        }
        other => Err(GgufError::UnknownValueType(other)),
    }
}
