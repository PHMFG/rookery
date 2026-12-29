use serde_json::Value;

use crate::bytes::Bytes;

pub(crate) struct Accessor {
    bytes: Bytes,
    kind: ComponentType,
    normalized: bool,
    columns: usize,
    stride: usize,
    rows: usize,
}

impl Accessor {
    pub fn new(description: &Value, view: &Value, view_bytes: &Bytes) -> Option<Self> {
        let columns = match description["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let kind = ComponentType::from_code(description["componentType"].as_u64()?)?;
        let rows = size(&description["count"]);
        let width = columns * kind.bytes();
        let stride = match size(&view["byteStride"]) {
            0 => width,
            stride => stride,
        };
        let bytes = view_bytes.from(size(&description["byteOffset"]))?;
        let end = rows.checked_sub(1)?.checked_mul(stride)?;
        if bytes.len() < end.checked_add(width)? {
            return None;
        }
        Some(Self {
            bytes,
            kind,
            normalized: description["normalized"].as_bool().unwrap_or(false),
            columns,
            stride,
            rows,
        })
    }

    pub const fn rows(&self) -> usize {
        self.rows
    }

    pub fn row<const N: usize>(&self, number: usize) -> Option<[f32; N]> {
        if number >= self.rows || N > self.columns {
            return None;
        }
        let row = self.bytes.get(number.checked_mul(self.stride)?..)?;
        let mut values = [0.0; N];
        for (value, bytes) in values.iter_mut().zip(row.chunks_exact(self.kind.bytes())) {
            *value = self.kind.read(bytes, self.normalized) as f32;
        }
        Some(values)
    }

    pub fn index(&self, number: usize) -> Option<u32> {
        let row = self.bytes.get(number.checked_mul(self.stride)?..)?;
        let value = self
            .kind
            .read(row.get(..self.kind.bytes())?, self.normalized);
        Some(value as u32)
    }
}

#[derive(Clone, Copy)]
enum ComponentType {
    SignedByte,
    UnsignedByte,
    SignedShort,
    UnsignedShort,
    UnsignedInt,
    Float,
}

impl ComponentType {
    const fn from_code(code: u64) -> Option<Self> {
        match code {
            5120 => Some(Self::SignedByte),
            5121 => Some(Self::UnsignedByte),
            5122 => Some(Self::SignedShort),
            5123 => Some(Self::UnsignedShort),
            5125 => Some(Self::UnsignedInt),
            5126 => Some(Self::Float),
            _ => None,
        }
    }

    const fn bytes(self) -> usize {
        match self {
            Self::SignedByte | Self::UnsignedByte => 1,
            Self::SignedShort | Self::UnsignedShort => 2,
            Self::UnsignedInt | Self::Float => 4,
        }
    }

    fn read(self, bytes: &[u8], normalized: bool) -> f64 {
        let four = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 4]);
        let two = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 2]);
        let first = bytes.first().copied().unwrap_or(0);
        let (value, max) = match self {
            Self::SignedByte => (f64::from(first.cast_signed()), f64::from(i8::MAX)),
            Self::UnsignedByte => (f64::from(first), f64::from(u8::MAX)),
            Self::SignedShort => (
                f64::from(i16::from_le_bytes(two(bytes))),
                f64::from(i16::MAX),
            ),
            Self::UnsignedShort => (
                f64::from(u16::from_le_bytes(two(bytes))),
                f64::from(u16::MAX),
            ),
            Self::UnsignedInt => (f64::from(u32::from_le_bytes(four(bytes))), 1.0),
            Self::Float => (f64::from(f32::from_le_bytes(four(bytes))), 1.0),
        };
        if normalized {
            (value / max).max(-1.0)
        } else {
            value
        }
    }
}

pub(crate) fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

pub(crate) fn size(value: &Value) -> usize {
    index(value).unwrap_or(0)
}
