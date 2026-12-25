use crate::debugging::debugger::*;
use std::fmt::Display;

impl Display for FnEnvelope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FnEnvelope::TCResult(res) => match res {
                Ok(val) => write!(f, "({},\n{})", val.0, val.1),
                Err(err) => write!(f, "{}", err),
            },
            FnEnvelope::OCResult(res) => match res {
                Ok(val) => write!(
                    f,
                    "loans: {},\nexcl: {}",
                    val.loans, val.reborrow_exclusion_list
                ),
                Err(err) => write!(f, "{}", err),
            },
        }
    }
}
