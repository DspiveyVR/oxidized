// use std::println;

// use oxidized::debugging::debugger::{Debugger, DebuggerState, StepResult};
// use oxidized::static_analysis::data_structures::ConcreteTyping;

use oxidized::{
    debugging::debugger::{Debugger, DebuggerStateOld, StepResult},
    static_analysis::data_structures::ConcreteTyping,
};

fn main() {
    let program = "

        letrgn<'x, 'y> {
            let x: u32 = 5;
            let a: &'x uniq u32 = &'x uniq x;
            let b: &'y uniq &'x uniq u32 = &'y uniq a;
            a
        }

    ";

    let ast = oxidized::parser::ExprParser::new().parse(program).unwrap();
    println!("{}", ast);

    let state = unwrap_state(ast.typecheck(ConcreteTyping::new(), ConcreteTyping::new()));
    let mut state_machine = Debugger::new(state);

    let result = state_machine.evaluate();
    match result {
        Ok(val) => println!("{}", val),
        Err(err) => println!("{}", err),
    }
}

fn unwrap_state(result: StepResult) -> Box<dyn DebuggerStateOld> {
    let env = result.unwrap();
    match env.return_val {
        oxidized::debugging::debugger::EvalReturn::DebuggerState(state) => state,
        oxidized::debugging::debugger::EvalReturn::FnResult(_) => panic!(),
    }
}
