use crate::debugging::debugger::*;
use crate::debugging::oc_state::OC0ParamFn;
use crate::debugging::oc_state::OCResult;
use crate::static_analysis::data_structures::*;
use color_print::cprintln;
use core::panic;
use std::println;
use std::vec;

pub type TCFnResult = Result<(ConcreteTyping, Type), OxidizedError>;
// FIXME: For now i'll ignore the continuation typing
type TC0ParamFn = dyn FnOnce() -> StepResult;
type TCLoanParamFn = dyn FnOnce(VecSet<Loan>) -> StepResult;
type TC1ParamFn = dyn FnOnce(ConcreteTyping) -> StepResult;
type TCPopVarsFn = dyn FnOnce(TCFnResult) -> StepResult;
type TC2ParamFn = dyn FnOnce(ConcreteTyping, Type) -> StepResult;
type TC3ParamFn = dyn FnOnce(ConcreteTyping, Type, Type) -> StepResult;

#[derive(Clone)]
pub struct TCEnvStateCapture {
    pub(crate) stack_typing: ConcreteTyping,
    pub(crate) continuation_typing: ConcreteTyping,
}

pub struct TExprState {
    e_fn: Option<Box<TC0ParamFn>>,
    env_state: TCEnvStateCapture,
    method_name: String,
}

pub struct TCheckOState {
    check_fn: Option<Box<OC0ParamFn>>,
    oc_result: Option<OCResult>,
    e_fn: Option<Box<TCLoanParamFn>>,
    env_state: TCEnvStateCapture,
    method_name: String,
}

pub struct TLetrgnState {
    e_fn: Option<Box<TC0ParamFn>>,
    pop_vars_fn: Option<Box<TCPopVarsFn>>,
    env_state: TCEnvStateCapture,
    pub(crate) e_result: Option<TCFnResult>,
    method_name: String,
}

pub struct TSeqState {
    e1_fn: Option<Box<TC0ParamFn>>,
    e2_fn: Option<Box<TC1ParamFn>>,
    env_state: TCEnvStateCapture,
    pub(crate) e1_result: Option<TCFnResult>,
    method_name: String,
}

pub struct TLetState {
    e1_fn: Option<Box<TC0ParamFn>>,
    binding_fn: Option<Box<TC2ParamFn>>,
    e2_fn: Option<Box<TC1ParamFn>>,
    gc_fn: Option<Box<TC3ParamFn>>,
    env_state: TCEnvStateCapture,
    pub(crate) e1_result: Option<TCFnResult>,
    pub(crate) binding_result: Option<TCFnResult>,
    method_name: String,
}

pub struct TAssignState {
    e_fn: Option<Box<TC0ParamFn>>,
    binding_fn: Option<Box<TC2ParamFn>>,
    env_state: TCEnvStateCapture,
    method_name: String,
}

impl DebuggerStateOld for TExprState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: e_fn()</yellow>");
        }
        let mut e_return = (self.e_fn.take().unwrap())()?;
        e_return.yielded_state = Some(self);
        Ok(e_return)
    }

    fn step_over(self: Box<Self>) -> StepResult {
        self.step_into()
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn handle_result(self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                }

                Ok(EvalReturn::FnResult(Ok(FnResultEnvelope::TCResult(result))))
            }
            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
        }
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn get_state_name(&self) -> String {
        "Expr".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TExprState {
    pub fn new_obj<TC0ParamFn: FnOnce() -> StepResult + 'static>(
        e_fn: TC0ParamFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                e_fn: Some(Box::new(e_fn)),
                env_state,
                method_name,
            })),
        })
    }
}

impl DebuggerStateOld for TCheckOState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if let Some(_) = self.oc_result {
            return self.step_over();
        }
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: check_fn()</yellow>");
        }
        let mut oc_return = (self.check_fn.take().unwrap())()?;
        oc_return.yielded_state = Some(self);
        Ok(oc_return)
    }

    fn step_over(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_over]]\n{}</red>", self);
        }
        if let Some(result) = self.oc_result.clone() {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: e_fn({})</yellow>", result.clone()?.loans,);
            }
            let mut e_return = (self.e_fn.take().unwrap())(result?.loans)?;
            e_return.yielded_state = Some(self);
            Ok(e_return)
        } else {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: check_fn()</yellow>");
            }
            let oc_return = (self.check_fn.take().unwrap())()?;
            match oc_return {
                StepEnvelope {
                    return_val: EvalReturn::FnResult(result),
                    ..
                } => {
                    let oc_result = result?;
                    match oc_result {
                        FnResultEnvelope::OCResult(oc_result) => {
                            self.oc_result = Some(oc_result.clone());
                            let oc_value = oc_result?;
                            if DEBUG_OUTPUT {
                                cprintln!(
                                    "<yellow>[called]: e_fn({})</yellow>",
                                    oc_value.clone().loans,
                                );
                            }
                            let mut e_return = (self.e_fn.take().unwrap())(oc_value.loans)?;
                            e_return.yielded_state = Some(self);
                            Ok(e_return)
                        }
                        FnResultEnvelope::TCResult(_) => panic!("Unexpected match"),
                    }
                }
                StepEnvelope {
                    return_val: EvalReturn::DebuggerState(state),
                    ..
                } => {
                    let oc_result = state.evaluate()?;
                    match oc_result {
                        FnResultEnvelope::OCResult(oc_result) => {
                            self.oc_result = Some(oc_result.clone());
                            let oc_value = oc_result?;

                            if DEBUG_OUTPUT {
                                cprintln!(
                                    "<yellow>[called]: e_fn({})</yellow>",
                                    oc_value.clone().loans,
                                );
                            }
                            let mut e_return = (self.e_fn.take().unwrap())(oc_value.loans)?;
                            e_return.yielded_state = Some(self);
                            Ok(e_return)
                        }
                        FnResultEnvelope::TCResult(_) => panic!("Unexpected match"),
                    }
                }
            }
        }
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn handle_result(mut self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                }

                Ok(EvalReturn::FnResult(Ok(FnResultEnvelope::TCResult(result))))
            }
            FnResultEnvelope::OCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.loans,
                        result.clone()?.reborrow_exclusion_list,
                        self
                    );
                }

                if let None = self.oc_result {
                    self.oc_result = Some(result);
                    Ok(EvalReturn::DebuggerState(self))
                } else {
                    Ok(EvalReturn::FnResult(Ok(FnResultEnvelope::OCResult(result))))
                }
            }
        }
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn get_state_name(&self) -> String {
        "CheckO".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TCheckOState {
    pub fn new_obj<
        OC0ParamFn: FnOnce() -> StepResult + 'static,
        TCLoanParamFn: FnOnce(VecSet<Loan>) -> StepResult + 'static,
    >(
        check_fn: OC0ParamFn,
        e_fn: TCLoanParamFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                check_fn: Some(Box::new(check_fn)),
                e_fn: Some(Box::new(e_fn)),
                env_state,
                oc_result: None,
                method_name,
            })),
        })
    }
}

impl DebuggerStateOld for TLetrgnState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: e_fn()</yellow>");
        }
        let mut e_return = (self.e_fn.take().unwrap())()?;
        e_return.yielded_state = Some(self);
        Ok(e_return)
    }

    fn step_over(self: Box<Self>) -> StepResult {
        self.step_into()
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn handle_result(mut self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                    cprintln!(
                        "<yellow>[called]: pop_vars_fn(({}, {}))</yellow>",
                        result.clone()?.0,
                        result.clone()?.1
                    );
                }
                let pop_var_val = (self.pop_vars_fn.take().unwrap())(result)?;
                Ok(pop_var_val.return_val)
            }
            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
        }
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn get_state_name(&self) -> String {
        "Letrgn".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TLetrgnState {
    pub fn new_obj<
        TC0ParamFn: FnOnce() -> StepResult + 'static,
        TCPopVarsFn: FnOnce(TCFnResult) -> StepResult + 'static,
    >(
        e_fn: TC0ParamFn,
        pop_vars_fn: TCPopVarsFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                e_fn: Some(Box::new(e_fn)),
                pop_vars_fn: Some(Box::new(pop_vars_fn)),
                env_state,
                e_result: None,
                method_name,
            })),
        })
    }
}

impl DebuggerStateOld for TSeqState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if let Some(_) = self.e1_result {
            return self.step_over();
        }
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: e1_fn()</yellow>");
        }
        let mut e1_result = (self.e1_fn.take().unwrap())()?;
        e1_result.yielded_state = Some(self);
        Ok(e1_result)
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn handle_result(mut self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                }

                if let None = self.e1_result {
                    self.e1_result = Some(result.clone());
                    Ok(EvalReturn::DebuggerState(self))
                } else {
                    Ok(EvalReturn::FnResult(Ok(FnResultEnvelope::TCResult(result))))
                }
            }
            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
        }
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn step_over(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_over]]\n{}</red>", self);
        }
        if let Some(result) = self.e1_result.clone() {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: e2_fn({})</yellow>", result.clone()?.0,);
            }
            let mut e2_return = (self.e2_fn.take().unwrap())(result?.0)?;
            e2_return.yielded_state = Some(self);
            Ok(e2_return)
        } else {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: e1_fn()</yellow>");
            }
            let e1_return = (self.e1_fn.take().unwrap())()?;
            match e1_return {
                StepEnvelope {
                    return_val: EvalReturn::FnResult(result),
                    ..
                } => {
                    let e1_result = result?;
                    match e1_result {
                        FnResultEnvelope::TCResult(e1_result) => {
                            self.e1_result = Some(e1_result.clone());
                            let e1_value = e1_result?;
                            if DEBUG_OUTPUT {
                                cprintln!(
                                    "<yellow>[called]: e2_fn({})</yellow>",
                                    e1_value.clone().0,
                                );
                            }
                            let mut e2_return = (self.e2_fn.take().unwrap())(e1_value.0)?;
                            e2_return.yielded_state = Some(self);
                            Ok(e2_return)
                        }
                        FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                    }
                }
                StepEnvelope {
                    return_val: EvalReturn::DebuggerState(state),
                    ..
                } => {
                    let e1_result = state.evaluate()?;
                    match e1_result {
                        FnResultEnvelope::TCResult(e1_result) => {
                            self.e1_result = Some(e1_result.clone());
                            let e1_value = e1_result?;

                            if DEBUG_OUTPUT {
                                cprintln!(
                                    "<yellow>[called]: e2_fn({})</yellow>",
                                    e1_value.clone().0,
                                );
                            }
                            let mut e2_return = (self.e2_fn.take().unwrap())(e1_value.0)?;
                            e2_return.yielded_state = Some(self);
                            Ok(e2_return)
                        }
                        FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                    }
                }
            }
        }
    }

    fn get_state_name(&self) -> String {
        "Seq".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TSeqState {
    pub fn new_obj<
        TC0ParamFn: FnOnce() -> StepResult + 'static,
        TC1ParamFn: FnOnce(ConcreteTyping) -> StepResult + 'static,
    >(
        e1_fn: TC0ParamFn,
        e2_fn: TC1ParamFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                e1_fn: Some(Box::new(e1_fn)),
                e2_fn: Some(Box::new(e2_fn)),
                env_state,
                e1_result: None,
                method_name,
            })),
        })
    }
}

impl DebuggerStateOld for TAssignState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: e_fn()</yellow>");
        }
        let mut e_result = (self.e_fn.take().unwrap())()?;
        e_result.yielded_state = Some(self);
        Ok(e_result)
    }

    fn step_over(self: Box<Self>) -> StepResult {
        self.step_into()
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn handle_result(mut self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                }

                let result_val = result?;

                if DEBUG_OUTPUT {
                    cprintln!(
                        "<yellow>[called]: binding_fn({}, {})</yellow>",
                        result_val.clone().0,
                        result_val.clone().1
                    );
                }
                let binding_return_val =
                    (self.binding_fn.take().unwrap())(result_val.0, result_val.1)?;
                if let EvalReturn::FnResult(result) = &binding_return_val.return_val {
                    Ok(EvalReturn::FnResult(result.clone()))
                } else {
                    panic!("Unexpected match");
                }
            }
            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
        }
    }

    fn get_state_name(&self) -> String {
        "Assign".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TAssignState {
    pub fn new_obj<
        TC0ParamFn: FnOnce() -> StepResult + 'static,
        TC2ParamFn: FnOnce(ConcreteTyping, Type) -> StepResult + 'static,
    >(
        e_fn: TC0ParamFn,
        binding_fn: TC2ParamFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                e_fn: Some(Box::new(e_fn)),
                binding_fn: Some(Box::new(binding_fn)),
                env_state,
                method_name,
            })),
        })
    }
}

impl DebuggerStateOld for TLetState {
    fn step_into(mut self: Box<Self>) -> StepResult {
        if let Some(_) = self.e1_result {
            return self.step_over();
        }
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_into]]\n{}</red>", self);
            cprintln!("<yellow>[called]: e1_fn()</yellow>");
        }
        let mut e1_result = (self.e1_fn.take().unwrap())()?;
        e1_result.yielded_state = Some(self);
        Ok(e1_result)
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[evaluate]]\n{}</red>", self);
        }
        let mut debugger = Debugger::new(self);
        debugger._evaluate()
    }

    fn get_state_capture(&self) -> StateCapture {
        StateCapture::TCEnvStateCapture(self.env_state.clone())
    }

    fn step_over(mut self: Box<Self>) -> StepResult {
        if DEBUG_OUTPUT {
            cprintln!("<red>[[step_over]]\n{}</red>", self);
        }
        if let Some(result) = self.binding_result.clone() {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: e2_fn({})</yellow>", result.clone()?.0,);
            }
            let mut e2_return = (self.e2_fn.take().unwrap())(result?.0)?;
            e2_return.yielded_state = Some(self);
            Ok(e2_return)
        } else {
            if DEBUG_OUTPUT {
                cprintln!("<yellow>[called]: e1_fn()</yellow>");
            }
            let e1_return = (self.e1_fn.take().unwrap())()?;
            match e1_return {
                StepEnvelope {
                    return_val: EvalReturn::FnResult(result),
                    ..
                } => match result? {
                    FnResultEnvelope::TCResult(result) => {
                        self.e1_result = Some(result.clone());
                        let e1_value = result?;
                        if DEBUG_OUTPUT {
                            cprintln!(
                                "<yellow>[called]: binding_fn({}, {})</yellow>",
                                e1_value.clone().0,
                                e1_value.clone().1
                            );
                        }
                        let binding_return =
                            (self.binding_fn.take().unwrap())(e1_value.0, e1_value.1)?;
                        match binding_return {
                            StepEnvelope {
                                return_val: EvalReturn::FnResult(result),
                                ..
                            } => match result? {
                                FnResultEnvelope::TCResult(result) => {
                                    let binding_value = result?;
                                    if DEBUG_OUTPUT {
                                        cprintln!(
                                            "<yellow>[called]: e2_fn({})</yellow>",
                                            binding_value.clone().0,
                                        );
                                    }
                                    let mut e2_return =
                                        (self.e2_fn.take().unwrap())(binding_value.0)?;
                                    e2_return.yielded_state = Some(self);
                                    Ok(e2_return)
                                }
                                FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                            },
                            StepEnvelope {
                                return_val: EvalReturn::DebuggerState(_),
                                ..
                            } => {
                                panic!("Unexpected match");
                            }
                        }
                    }
                    FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                },
                StepEnvelope {
                    return_val: EvalReturn::DebuggerState(state),
                    ..
                } => {
                    let e1_result = state.evaluate();
                    match e1_result? {
                        FnResultEnvelope::TCResult(e1_result) => {
                            self.e1_result = Some(e1_result.clone());
                            let e1_value = e1_result?;
                            if DEBUG_OUTPUT {
                                cprintln!(
                                    "<yellow>[called]: binding_fn({}, {})</yellow>",
                                    e1_value.clone().0,
                                    e1_value.clone().1
                                );
                            }
                            let binding_return =
                                (self.binding_fn.take().unwrap())(e1_value.0, e1_value.1)?;
                            match binding_return {
                                StepEnvelope {
                                    return_val: EvalReturn::FnResult(result),
                                    ..
                                } => match result? {
                                    FnResultEnvelope::TCResult(result) => {
                                        self.binding_result = Some(result.clone());
                                        let binding_value = result?;
                                        if DEBUG_OUTPUT {
                                            cprintln!(
                                                "<yellow>[called]: e2_fn({})</yellow>",
                                                binding_value.clone().0,
                                            );
                                        }
                                        let mut e2_return =
                                            (self.e2_fn.take().unwrap())(binding_value.0)?;
                                        e2_return.yielded_state = Some(self);
                                        Ok(e2_return)
                                    }
                                    FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                                },
                                StepEnvelope {
                                    return_val: EvalReturn::DebuggerState(_),
                                    ..
                                } => {
                                    panic!("Unexpected match");
                                }
                            }
                        }
                        FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                    }
                }
            }
        }
    }

    fn handle_result(mut self: Box<Self>, result: FnResultEnvelope) -> Result<EvalReturn, OxidizedError> {
        match result {
            FnResultEnvelope::TCResult(result) => {
                if DEBUG_OUTPUT {
                    cprintln!(
                        "<red>[[handle_result]]: \n<white>({}, {})</white>\n{}</red>",
                        result.clone()?.0,
                        result.clone()?.1,
                        self
                    );
                }
                if let Some(binding_result) = self.binding_result.clone() {
                    let result_val = result?;
                    let binding_result_val = binding_result?;

                    if DEBUG_OUTPUT {
                        cprintln!(
                            "<yellow>[called]: gc_fn({}, {}, {})</yellow>",
                            result_val.clone().0,
                            result_val.clone().1,
                            binding_result_val.clone().1
                        );
                    }
                    // It is possible that the type originally bound was reassigned before the gc_fn was called.
                    let current_bound_type = result_val.0.clone().lookup_type(Place {
                        variable: binding_result_val.1.variable.unwrap(),
                        path: vec![],
                    })?;
                    let gc_return_val = (self.gc_fn.take().unwrap())(
                        result_val.0,
                        result_val.1,
                        current_bound_type,
                    )?;
                    Ok(gc_return_val.return_val)
                } else {
                    self.e1_result = Some(result.clone());
                    let result_val = result?;

                    if DEBUG_OUTPUT {
                        cprintln!(
                            "<yellow>[called]: binding_fn({}, {})</yellow>",
                            result_val.clone().0,
                            result_val.clone().1
                        );
                    }
                    let binding_return_val =
                        (self.binding_fn.take().unwrap())(result_val.0, result_val.1)?;
                    if let EvalReturn::FnResult(result) = binding_return_val.return_val {
                        match result? {
                            FnResultEnvelope::TCResult(result) => {
                                self.binding_result = Some(result.clone())
                            }
                            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
                        }
                    } else {
                        panic!("Unexpected match");
                    }
                    Ok(EvalReturn::DebuggerState(self))
                }
            }
            FnResultEnvelope::OCResult(ocfn_return) => todo!(),
        }
    }

    fn get_state_name(&self) -> String {
        "Let".to_string()
    }

    fn get_method_name(&self) -> String {
        self.method_name.clone()
    }
}

impl TLetState {
    pub fn new_obj<
        TC0ParamFn: FnOnce() -> StepResult + 'static,
        TC1ParamFn: FnOnce(ConcreteTyping) -> StepResult + 'static,
        TC2ParamFn: FnOnce(ConcreteTyping, Type) -> StepResult + 'static,
        TC3ParamFn: FnOnce(ConcreteTyping, Type, Type) -> StepResult + 'static,
    >(
        e1_fn: TC0ParamFn,
        binding_fn: TC2ParamFn,
        e2_fn: TC1ParamFn,
        gc_fn: TC3ParamFn,
        env_state: TCEnvStateCapture,
        method_name: String,
    ) -> StepResult {
        Ok(StepEnvelope {
            yielded_state: None,
            return_val: EvalReturn::DebuggerState(Box::new(Self {
                e1_fn: Some(Box::new(e1_fn)),
                binding_fn: Some(Box::new(binding_fn)),
                e2_fn: Some(Box::new(e2_fn)),
                gc_fn: Some(Box::new(gc_fn)),
                env_state,
                e1_result: None,
                binding_result: None,
                method_name,
            })),
        })
    }
}
