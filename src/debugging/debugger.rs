/*
    For TC and OC states:
        fn fields have optional types so that they can be taken in order to prevent "partailly moved" errors when trying to return self
        after calling one of these functions. self is returned by the step functions in order to transfer ownership back to the caller.
*/

use crate::debugging::oc_state::OCResult;
use crate::debugging::oc_state::ODerefStateCapture;
use crate::debugging::oc_state::OSafePlaceStateCapture;
use crate::debugging::tc_state::*;
use crate::static_analysis::auxiliary::get_unit;
use crate::static_analysis::data_structures::*;
use color_print::cprintln;
use std::fmt::Display;
use std::println;
use std::vec;

pub const DEBUG_OUTPUT: bool = true;
pub const PRINT_STACK: bool = false;

#[derive(Clone)]
pub enum FnResultEnvelope {
    TCResult(TCFnResult),
    OCResult(OCResult),
}

pub type GenericFnResult = Result<FnResultEnvelope, OxidizedError>;

pub enum EvalReturn {
    FnResult(GenericFnResult),
    DebuggerState(Box<dyn DebuggerStateOld>),
}

impl EvalReturn {
    pub fn new_tcfn_result(stack_typing: ConcreteTyping, typ: Type) -> Self {
        EvalReturn::FnResult(Ok(FnResultEnvelope::TCResult(Ok((stack_typing, typ)))))
    }

    pub fn new_ocfn_result(loans: VecSet<Loan>, reborrow_exclusion_list: VecSet<Place>) -> Self {
        EvalReturn::FnResult(Ok(FnResultEnvelope::OCResult(Ok(
            super::oc_state::OCFnReturn {
                loans,
                reborrow_exclusion_list,
            },
        ))))
    }

    // pub fn new_debugger_state(state: Box<dyn DebuggerState>) {
    //     EvalReturn::DebuggerState(state)
    // }
}

pub struct StepEnvelope {
    pub yielded_state: Option<Box<dyn DebuggerStateOld>>, // Returns ownership to the caller. Functions stored in the state are consumed with .take() so that ownership of the state can be transferred again.
    pub return_val: EvalReturn,                        // Result of TC/OC function.
}

impl StepEnvelope {
    pub fn new_tcfn_result(stack_typing: ConcreteTyping, typ: Type) -> Self {
        Self {
            yielded_state: None,
            return_val: EvalReturn::new_tcfn_result(stack_typing, typ),
        }
    }

    pub fn new_ocfn_result(loans: VecSet<Loan>, reborrow_exclusion_list: VecSet<Place>) -> Self {
        Self {
            yielded_state: None,
            return_val: EvalReturn::new_ocfn_result(loans, reborrow_exclusion_list),
        }
    }
}

pub type StepResult = Result<StepEnvelope, OxidizedError>;

#[derive(Clone)]
pub enum StateCapture {
    OSafePlaceStateCapture(OSafePlaceStateCapture),
    ODerefStateCapture(ODerefStateCapture),
    TCEnvStateCapture(TCEnvStateCapture),
}

/*
TODO:

remember to fix these after implementing debugger stuff:

rejected:
  tests/typecheck_tests.rs (full_program@30.snap)
  tests/typecheck_tests.rs (full_program@37.snap)
  tests/typecheck_tests.rs (full_program@38.snap)
  tests/typecheck_tests.rs (full_program@39.snap)
skipped:
  tests/typecheck_tests.rs (full_program@40.snap)
  tests/typecheck_tests.rs (full_program@41.snap)


*/

/*

Create trait for TC/OC functions (name pending). States hold a vec of objects of this trait.
Will need an enum type like GenericFnResult but for parameters. The struct for this function trait will hold the parameter object
and the function itself.

I think the step logic can be made more generic, where the order of the functions in the vec determines the order of execution, and
they contain an enum or bool to determine lazy or eager evaluation. The result of each function (other than the last) must be stored
in the state and passed to the next function in the vec after it finishes executing.

*/

// NEW STUFF

pub enum ParameterEnvelope {
    TCLoanParamList(TCLoanParamList),
}

pub struct TCLoanParamList {
    loans: VecSet<Loan>,
}

pub enum StepFunctionEnvelope {
    StepFunction(Box<dyn StepFunction>),
    EvalHookedStepFunction(Box<dyn EvalHookedStepFunction>),
}

// TODO: these function types will contain a field that holds the eval hook.
pub trait EvalHookedStepFunction : StepFunction {
    fn get_eval_hook(self: Box<Self>) -> Box<dyn EvalHook>;
}

pub trait StepFunction {
    fn run(self: Box<Self>, params: ParameterEnvelope) -> StepResult;
    fn is_eagerly_evaluated(&self) -> bool;
    fn evaluate(self: Box<Self>) -> GenericFnResult;
}

pub trait EvalHook {
    fn run(self: Box<Self>, params: ParameterEnvelope) -> StepResult;
}

struct TCLoanParamFn {
    function: Box<dyn FnOnce(VecSet<Loan>) -> StepResult>,
    is_eagerly_evaluated: bool,
}

impl StepFunction for StepFunctionEnvelope {
    fn run(self: Box<Self>, params: ParameterEnvelope) -> StepResult {
        todo!()
    }

    fn is_eagerly_evaluated(&self) -> bool {
        todo!()
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        todo!()
    }
}

impl StepFunction for TCLoanParamFn {
    fn run(self: Box<Self>, params: ParameterEnvelope) -> StepResult {
        todo!()
    }

    fn is_eagerly_evaluated(&self) -> bool {
        todo!()
    }

    fn evaluate(self: Box<Self>) -> GenericFnResult {
        todo!()
    }
}

pub struct DebuggerState {
    functions: Vec<Box<>>
}

/*
    Not really sure if this will make things easier or harder in the future. some of the step_into, over, and eval methods
    have custom logic for different states, so can I make the state logic unified and have the differences be in the function trait objects?
    I think in this case I would need different hook types for those different scenarios. Not sure if what I'm trying to do is feasible
    or practical.


    OCState step_into might require a hook that takes in the OC function as a parameter. OCDeref needs an eval hook for the step over.
    OCDeref needs a step into hook for the iterator logic.
*/

// END NEW STUFF

// TODO: Figure out if these states can be made more generic for different rules I implement in the future.
// Right now they're hard to implement and use a lot of code. Could I make some kind of factory?
pub trait DebuggerStateOld: Display {
    fn step_into(self: Box<Self>) -> StepResult;

    fn step_over(self: Box<Self>) -> StepResult;

    fn evaluate(self: Box<Self>) -> GenericFnResult;

    // If a step method on a state returns a result, the state machine will call this method on the next
    // state on the stack so it can assign its result properties and/or call other functions like gc_fn.
    fn handle_result(
        self: Box<Self>,
        result: FnResultEnvelope,
    ) -> Result<EvalReturn, OxidizedError>;

    fn get_state_capture(&self) -> StateCapture;

    fn get_state_name(&self) -> String;

    fn get_method_name(&self) -> String;
}

pub struct Debugger {
    states: Vec<Box<dyn DebuggerStateOld>>,
    si_count: u32,
    so_count: u32,
}

impl Debugger {
    fn print_stack(&self) {
        println!("======================");
        for (i, state) in self.states.iter().enumerate() {
            cprintln!("<blue>[{}]</blue><green>\n{}</green>", i, state);
        }
        println!("----------------------");
    }

    fn push_state(&mut self, state: Box<dyn DebuggerStateOld>) {
        self.states.push(state);
        if DEBUG_OUTPUT {
            cprintln!(
                "<yellow>(push) {}</yellow>",
                if !PRINT_STACK {
                    format!("{}", self.states.last().unwrap())
                } else {
                    "".to_string()
                }
            );
            if PRINT_STACK {
                self.print_stack();
            }
        }
    }

    fn pop_state(&mut self) -> Option<Box<dyn DebuggerStateOld>> {
        let state = self.states.pop();
        if DEBUG_OUTPUT {
            cprintln!(
                "<yellow>(pop) {}</yellow>",
                if !PRINT_STACK {
                    if let Some(state) = &state {
                        format!("{}", state)
                    } else {
                        "".to_string()
                    }
                } else {
                    "".to_string()
                }
            );
            if PRINT_STACK {
                self.print_stack();
            }
        }
        state
    }

    pub fn new(state: Box<dyn DebuggerStateOld>) -> Self {
        Self {
            states: vec![state],
            si_count: 0,
            so_count: 0,
        }
    }

    pub fn evaluate(&mut self) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<cyan>Eval Begin</cyan>");
        }
        while !self.states.is_empty() {
            match self.step_over() {
                Ok((Some(final_result), Some(prev_result))) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    match final_result {
                        FnResultEnvelope::TCResult(final_result) => {
                            println!("[[final_result]]:\n{}\n[[prev_result]]:", final_result?.0);
                        }
                        FnResultEnvelope::OCResult(final_result) => {
                            let val = final_result?;

                            println!(
                                "loans: {},\nexcl: {}",
                                val.loans, val.reborrow_exclusion_list
                            );
                        }
                    }
                    return Ok(prev_result);
                }
                Ok((Some(final_result), None)) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    return Ok(final_result);
                }
                Err(err) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    return Err(err);
                }
                _ => continue,
            }
        }
        panic!("failed to evaluate");
    }

    pub fn deep_evaluate(&mut self) -> Vec<(GenericFnResult, String)> {
        if DEBUG_OUTPUT {
            cprintln!("<cyan>Eval Begin</cyan>");
        }
        let mut results: Vec<(GenericFnResult, String)> = Vec::new();

        while !self.states.is_empty() {
            match self.step_into() {
                Ok((Some(final_result), Some(prev_result))) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }

                    results.push((Ok(prev_result), "PREV".to_string()));
                    results.push((Ok(final_result), "END".to_string()));
                    break;
                }
                Err(err) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    results.push((Err(err), "END".to_string()));
                    break;
                }
                _ => {
                    if let Some(state) = self.states.last() {
                        let env_state = state.get_state_capture();
                        match env_state {
                            StateCapture::TCEnvStateCapture(state_capture) => {
                                results.push((
                                    Ok(FnResultEnvelope::TCResult(Ok((
                                        state_capture.stack_typing,
                                        get_unit(),
                                    )))),
                                    state.get_method_name(),
                                ));
                            }
                            StateCapture::OSafePlaceStateCapture(state_capture) => {
                                results.push((
                                    Ok(FnResultEnvelope::TCResult(Ok((
                                        state_capture.stack_typing,
                                        get_unit(),
                                    )))),
                                    state.get_method_name(),
                                ));
                            }
                            StateCapture::ODerefStateCapture(state_capture) => {
                                results.push((
                                    Ok(FnResultEnvelope::TCResult(Ok((
                                        state_capture.stack_typing,
                                        get_unit(),
                                    )))),
                                    state.get_method_name(),
                                ));
                            }
                        }
                    }
                }
            }
        }

        results
    }

    // I wanted to be able to return the final and previous values in the eval method but that only works at the last step.
    // Since this method is called recursively by the other tc_state methods, returning the previous result multiple times
    // in this recursive loop leads to incorrect outputs.
    pub fn _evaluate(&mut self) -> GenericFnResult {
        if DEBUG_OUTPUT {
            cprintln!("<cyan>Eval Begin</cyan>");
        }
        while self.states.len() > 0 {
            match self.step_over() {
                Ok((Some(final_result), _)) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    // NOTE: Could this lead to bugs? if there's an Err it will be wrapped in an Ok so it might get lost.
                    return Ok(final_result);
                }
                Err(err) => {
                    if DEBUG_OUTPUT {
                        cprintln!("<cyan>Eval End</cyan>");
                    }
                    return Err(err);
                }
                _ => continue,
            }
        }
        panic!("failed to evaluate");
    }

    pub fn get_env_state(&self) -> (ConcreteTyping, ConcreteTyping) {
        if let Some(state) = self.states.last() {
            match state.get_state_capture() {
                StateCapture::TCEnvStateCapture(state_capture) => (
                    state_capture.stack_typing,
                    state_capture.continuation_typing,
                ),
                StateCapture::OSafePlaceStateCapture(state_capture) => (
                    state_capture.stack_typing,
                    state_capture.continuation_typing,
                ),
                StateCapture::ODerefStateCapture(state_capture) => (
                    state_capture.stack_typing,
                    state_capture.continuation_typing,
                ),
            }
        } else {
            (ConcreteTyping::new(), ConcreteTyping::new())
        }
    }

    pub fn step_into(
        &mut self,
    ) -> Result<(Option<FnResultEnvelope>, Option<FnResultEnvelope>), OxidizedError> {
        self.si_count += 1;
        if DEBUG_OUTPUT {
            cprintln!("<cyan>STATE_MACHINE step_into #{}</cyan>", self.si_count);
        }

        let top = self.pop_state().unwrap();
        let return_result = top.step_into()?;

        self.step(return_result)
    }

    pub fn step_over(
        &mut self,
    ) -> Result<(Option<FnResultEnvelope>, Option<FnResultEnvelope>), OxidizedError> {
        self.so_count += 1;
        if DEBUG_OUTPUT {
            cprintln!("<cyan>STATE_MACHINE step_over #{}</cyan>", self.so_count);
        }

        let top = self.pop_state().unwrap();
        let return_result = top.step_over()?;

        self.step(return_result)
    }

    fn step(
        &mut self,
        step_envelope: StepEnvelope,
    ) -> Result<(Option<FnResultEnvelope>, Option<FnResultEnvelope>), OxidizedError> {
        match step_envelope {
            StepEnvelope {
                return_val: EvalReturn::FnResult(result),
                ..
            } => {
                if let Some(next_top) = self.pop_state() {
                    let mut prev_result = result.clone();
                    let mut handle_result_state = next_top.handle_result(result.clone()?)?;

                    // Passes the results of evaluation to their parent expressions.
                    loop {
                        match handle_result_state {
                            EvalReturn::DebuggerState(state) => {
                                self.push_state(state);
                                break Ok((None, None));
                            }
                            EvalReturn::FnResult(next_result) => {
                                if self.states.len() > 0 {
                                    let next_top = self.pop_state().unwrap();
                                    prev_result = next_result.clone();
                                    handle_result_state =
                                        next_top.handle_result(next_result.clone()?)?;
                                } else {
                                    break Ok((Some(next_result?), Some(prev_result?)));
                                }
                            }
                        }
                    }
                } else {
                    Ok((Some(result?), None))
                }
            }
            StepEnvelope {
                yielded_state: last_top,
                return_val: EvalReturn::DebuggerState(state),
            } => {
                if let Some(state) = last_top {
                    self.push_state(state);
                }
                self.push_state(state);
                Ok((None, None))
            }
        }
    }
}
