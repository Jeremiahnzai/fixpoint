use serde::{Deserialize, Serialize};
use specta::Type;

/// Every UI reading is wrapped in this, so `0` can never stand in for "unknown" (H8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
pub enum Availability<T> {
    Value(T),
    NotSupported { reason: String },
    PermissionRequired,
    Error(String),
}

impl<T> Availability<T> {
    pub fn not_supported(reason: impl Into<String>) -> Self {
        Self::NotSupported {
            reason: reason.into(),
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Value(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self, Self::Value(_))
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Availability<U> {
        match self {
            Self::Value(v) => Availability::Value(f(v)),
            Self::NotSupported { reason } => Availability::NotSupported { reason },
            Self::PermissionRequired => Availability::PermissionRequired,
            Self::Error(e) => Availability::Error(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serialises_with_adjacent_tags() {
        let v: Availability<f64> = Availability::Value(42.5);
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            json!({"kind": "value", "data": 42.5})
        );
        let n: Availability<f64> = Availability::not_supported("no sensor");
        assert_eq!(
            serde_json::to_value(&n).unwrap(),
            json!({"kind": "notSupported", "data": {"reason": "no sensor"}})
        );
        let p: Availability<f64> = Availability::PermissionRequired;
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            json!({"kind": "permissionRequired"})
        );
    }

    #[test]
    fn unavailable_never_yields_a_value() {
        let n: Availability<u32> = Availability::Error("read failed".into());
        assert_eq!(n.value(), None);
        assert!(!n.is_available());
        assert_eq!(n.map(|x| x + 1), Availability::Error("read failed".into()));
    }
}
