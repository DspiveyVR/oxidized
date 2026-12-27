use crate::debugging::debugger::*;
use std::fmt::Display;

impl Display for FnResultEnvelope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FnResultEnvelope::TCResult(res) => match res {
                Ok(val) => write!(f, "({},\n{})", val.0, val.1),
                Err(err) => write!(f, "{}", err),
            },
            FnResultEnvelope::OCResult(res) => match res {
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
